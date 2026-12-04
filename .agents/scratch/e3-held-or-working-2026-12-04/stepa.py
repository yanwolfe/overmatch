"""Step A of `belt-one-displacement-review-2026-12-04.md` (finding 4): where the reach arm's lift
came from. Game state only (the hall tank's hull and belts on loose pieces, standing construction
and ground).

    stepa.py H M_TRACE R_TRACE [M_TRACE R_TRACE ...]   # traces plain or .gz

For each pair (one trajectory on arm M and on arm R), the stretch is arm M's hall-tank holds of
3 s or more within H s of the first command (the K0 reader's hold). Over the same stretch of
simulated time, on each arm, the mean vertical force on the hall tank as a share of its weight:
- the sampled support on standing construction and on terrain (`samp`, split by `on`);
- the runs on loose pieces, by the contact normal's dominant hull axis (`hull` bins: +y is a
  ground-facing normal, +x/-x lateral, +z/-z fore and aft, -y downward);
- of those, the diagonal ones (`diag`, when the trace has it: the hull-frame normal more than 30°
  from both the vertical and the lateral axis, |x| and |y| both over 0.5);
- the hull proxies (belly) and the bump stops on pieces.
"""
from __future__ import annotations

import gzip
import json
import math
import sys

SPAWN = (-388.987, 159.726)
FACES = ["+y", "+x", "-x", "+z", "-z", "-y"]


def rows_of(path, H):
    """The hall tank's rows up to H s past the first command (and the run lead before it)."""
    f = gzip.open(path, "rt") if path.endswith(".gz") else open(path)
    by = {}
    with f:
        for line in f:
            try:
                r = json.loads(line)
            except ValueError:
                continue
            first = by.setdefault(r["e"], [r])[0]
            if r is not first:
                by[r["e"]].append(r)
            if r["t"] > first["t"] + 10.0 + H:
                break
    hall = min(by, key=lambda e: math.dist((by[e][0]["pos"][0], by[e][0]["pos"][2]), SPAWN))
    return by[hall]


def holds(rows, t0, H):
    out, start = [], None
    for r in rows:
        if r["t"] > t0 + H:
            break
        if r["t"] < t0:
            continue
        if math.hypot(r["wv"][0], r["wv"][2]) < 0.2 and abs(r["cmd"][0]) > 0.5:
            start = start if start is not None else r["t"] - t0
        else:
            if start is not None:
                out.append((start, r["t"] - t0))
            start = None
    if start is not None:
        out.append((start, H))
    return [(a, b) for a, b in out if b - a >= 3.0]


def shares(rows, t0, spans):
    win = [r for r in rows if any(a <= r["t"] - t0 < b for a, b in spans)]
    W = rows[0]["m"] * 9.81
    n = len(win)
    mean = lambda f: sum(f(r) for r in win) / n / W * 100
    out = {"steps": n}
    out["standing"] = mean(lambda r: sum(s["fy"] for s in r["samp"] if s["on"] == "standing"))
    out["terrain"] = mean(lambda r: sum(s["fy"] for s in r["samp"] if s["on"] == "terrain"))
    for face in FACES:
        out[f"runs {face}"] = mean(lambda r: sum(h[6] for h in r["hull"]
                                                 if h[0].startswith("run") and h[1] == "piece" and h[2] == face))
        out[f"runs {face} normal"] = mean(lambda r: sum(h[4] for h in r["hull"]
                                                        if h[0].startswith("run") and h[1] == "piece" and h[2] == face))
    out["runs diag"] = mean(lambda r: sum(d[4] for d in r.get("diag", []) if d[1] == "piece")) if win and "diag" in win[0] else None
    out["runs diag normal"] = mean(lambda r: sum(d[3] for d in r.get("diag", []) if d[1] == "piece")) if win and "diag" in win[0] else None
    out["runs on ground"] = mean(lambda r: sum(h[6] for h in r["hull"] if h[0].startswith("run") and h[1] == "ground"))
    out["runs on standing"] = mean(lambda r: sum(h[6] for h in r["hull"] if h[0].startswith("run") and h[1] == "standing"))
    out["belly"] = mean(lambda r: sum(h[6] for h in r["hull"] if h[0] == "proxy" and h[1] == "piece"))
    out["stops"] = mean(lambda r: sum(h[6] for h in r["hull"] if h[0].startswith("stop") and h[1] == "piece"))
    out["speed"] = sum(math.hypot(r["wv"][0], r["wv"][2]) for r in win) / n if n else float("nan")
    return out


def main():
    H = float(sys.argv[1])
    paths = sys.argv[2:]
    result = {}
    for m_path, r_path in zip(paths[::2], paths[1::2]):
        m, r = rows_of(m_path, H), rows_of(r_path, H)
        t0m = next(x["t"] for x in m if x["cmd"][0] != 0)
        t0r = next(x["t"] for x in r if x["cmd"][0] != 0)
        spans = holds(m, t0m, H)
        sm, sr = shares(m, t0m, spans), shares(r, t0r, spans)
        name = f"{m_path} / {r_path}"
        result[name] = {"spans": spans, "M": sm, "R": sr}
        print(f"== {name}: arm M's holds within {H} s: {[(round(a, 1), round(b - a, 1)) for a, b in spans]}")
        for key in sm:
            fm = sm[key]
            fr = sr[key]
            fmt = lambda v: "-" if v is None else f"{v:7.1f}"
            print(f"  {key:22s} M {fmt(fm)}   R {fmt(fr)}")
    return result


if __name__ == "__main__":
    main()
