"""read.py SESSION_DIR: the hosted pricing session of `hosted-pricing-2026-12-17.md`, read per its
plan. Game state only: ticks of the game server, its loose building pieces, its constructions'
kernels and its tanks' hold on loose pieces.

SESSION_DIR holds `<trajectory>/<arm>-1/{results.json,ticks.json.gz,server.journal.gz}` for the arms
`m`, `a` and `m2` (`m`'s build again). Per trajectory the three drives are cut to the ticks all
three recorded, checked to step one world (`drive_price.world`, per tick), and read:

- each metric's mean per tick; per trajectory the effect `a - (m + m2) / 2` and the spread
  `|m - m2|`; a metric WINS (the alternative) or LOSES only with one sign on every trajectory and
  its smallest effect past the largest spread, else TIE (the plan's decision rule);
- destruction-36: the reach's dispatch by input size, in bins of bodies: the freeze's one call
  (`freeze_reach_us - reach_index_us` against `freeze_reach_bodies`) and the thaw's ticks with one
  call (`thaw_reach_us` against `reach_movers - freeze_reach_bodies`); the index build per leaf;
- the pin: `pin_us` per tick and its share of the mean tick; the ticks whose own wall time passes
  two budgets, and those whose start trails the clock by more than two budgets (the world's lag,
  `capread.Drive.lag_ms`);
- `Designs::of` at load: the server journal's `kernel_designs` lines, per design, per arm.
"""

from __future__ import annotations

import gzip
import json
import re
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts" / "aws"))
sys.path.insert(0, str(ROOT / "scripts" / "perf"))
from drive_price import world  # noqa: E402

ARMS = ("m", "a", "m2")
DETAILS = ("freeze_us", "freeze_reach_us", "reach_index_us", "thaw_us", "thaw_reach_us", "preload_us",
           "landing_us", "holes_us")
BINS = (1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024, 1 << 30)


def rows_of(folder: Path) -> tuple[dict, list[dict]]:
    result = json.loads((folder / "results.json").read_text())
    with gzip.open(folder / "ticks.json.gz", "rt") as text:
        lines = json.load(text)
    rows = sorted((r for line in lines for r in line["ticks"] if r["elapsed_s"] <= result["observe_s"]),
                  key=lambda r: r["tick"])
    if any(r["tick"] != i + 1 for i, r in enumerate(rows)):
        raise ValueError(f"{folder}: tick rows are broken")
    return result, rows


def metrics(r: dict) -> dict[str, float]:
    d, w, ph = r["detail"], r["work"], r["phases_us"]
    out = {name: d[name] for name in DETAILS}
    out["freeze_order_us"] = d["freeze_us"] - d["freeze_reach_us"]
    out["freeze_dispatch_us"] = d["freeze_reach_us"] - d["reach_index_us"]
    out["reach_us"] = out["freeze_dispatch_us"] + d["thaw_reach_us"]
    out["kernels_us"] = d["preload_us"] + d["landing_us"] + d["holes_us"]
    out["tick_us"] = r["tick_us"]
    out["pin_us"] = r["pin_us"]
    out["bound_us"], out["crumble_us"], out["structure_us"] = r["bound_us"], r["crumble_us"], r["structure_us"]
    out["publication_ecs_us"], out["physics_step_us"] = ph["publication_ecs_us"], ph["physics_step_us"]
    out["thaw_bodies"] = w["reach_movers"] - w["freeze_reach_bodies"]
    return out


def lag_ms(rows: list[dict]) -> list[float]:
    first, dt = rows[0], rows[0]["dt_s"]
    return [((r["elapsed_s"] - first["elapsed_s"]) - (r["tick"] - first["tick"]) * dt) * 1e3 for r in rows]


def pct(values: list[float], q: float) -> float:
    s = sorted(values)
    return s[min(len(s) - 1, max(0, round(q / 100 * (len(s) - 1))))]


def binned(rows: list[dict], size, value, keep=lambda r: True) -> dict[int, tuple[int, float]]:
    """Per bin upper edge: ticks and mean `value` over the ticks whose `size` falls in it."""
    out: dict[int, list[float]] = {}
    for r in rows:
        n = size(r)
        if n <= 0 or not keep(r):
            continue
        edge = next(b for b in BINS if n <= b)
        out.setdefault(edge, []).append(value(r))
    return {edge: (len(v), statistics.fmean(v)) for edge, v in sorted(out.items())}


def verdict(effects: list[float], spreads: list[float]) -> str:
    worst = max(spreads)
    if all(e < 0 for e in effects) and min(-e for e in effects) > worst:
        return "WINS"
    if all(e > 0 for e in effects) and min(effects) > worst:
        return "LOSES"
    return "TIE"


def designs(folder: Path) -> list[dict]:
    path = folder / "server.journal.gz"
    if not path.exists():
        return []
    with gzip.open(path, "rt", errors="replace") as text:
        return [json.loads(m.group(1)) for m in re.finditer(r"kernel_designs (\{[^}]*\})", text.read())]


def main(session: Path) -> None:
    trajectories = sorted(p for p in session.iterdir() if p.is_dir())
    per: dict[str, dict[str, dict]] = {}
    bins36: dict[str, dict[str, dict]] = {}
    load: dict[str, dict[str, list[dict]]] = {}
    for t in trajectories:
        drives = {arm: rows_of(t / f"{arm}-1") for arm in ARMS}
        n = min(len(rows) for _, rows in drives.values())
        cut = {arm: rows[:n] for arm, (_, rows) in drives.items()}
        diff = [i for i in range(n) if len({world(cut[arm][i]) for arm in ARMS}) > 1]
        print(f"== {t.name}: {n} common ticks; worlds differ on {len(diff)} ticks"
              + (f", first at tick {diff[0] + 1}" if diff else "")
              + "; valid " + ", ".join(f"{arm} {drives[arm][0]['valid']}" for arm in ARMS))
        per[t.name] = {}
        bins36[t.name] = {}
        load[t.name] = {}
        for arm in ARMS:
            rows = cut[arm]
            ms = [metrics(r) for r in rows]
            mean = {k: statistics.fmean(m[k] for m in ms) for k in ms[0]}
            budget = rows[0]["dt_s"] * 1e6
            lag = lag_ms(rows)
            ticks = [r["tick_us"] for r in rows]
            pin = [r["pin_us"] for r in rows]
            loaded = [r for r in rows if r["awake"] > 0]
            per[t.name][arm] = mean
            work = {k: sum(r["work"][k] for r in rows) for k in
                    ("reach_movers", "freeze_reach_bodies", "thaw_reach_calls", "reach_index_leaves")}
            active = {k: sum(1 for m in ms if m[k] > 0) for k in ("preload_us", "landing_us", "holes_us")}
            print(f"  {arm:2} tick mean {mean['tick_us'] / 1e3:.2f} ms, p99 {pct(ticks, 99) / 1e3:.2f}, max "
                  f"{max(ticks) / 1e3:.2f}; over budget {100 * sum(x > budget for x in ticks) / n:.1f} %; "
                  f"over two budgets {sum(x > 2 * budget for x in ticks)}; lag > two budgets "
                  f"{sum(x > 2 * budget / 1e3 for x in lag)} ticks ({100 * sum(x > 2 * budget / 1e3 for x in lag) / n:.0f} %), "
                  f"max {max(lag) / 1e3:.1f} s, end {lag[-1] / 1e3:.1f} s")
            print(f"     pin mean {statistics.fmean(pin):.1f} us ({100 * statistics.fmean(pin) / mean['tick_us']:.2f} % "
                  f"of the tick), over awake ticks {statistics.fmean(r['pin_us'] for r in loaded) if loaded else 0:.1f}, "
                  f"p99 {pct(pin, 99):.1f}, max {max(pin):.1f}; ticks with a pin {sum(p > 0 for p in pin)}")
            print(f"     work per tick: " + ", ".join(f"{k} {v / n:.1f}" for k, v in work.items())
                  + "; ticks with a kernel path: " + ", ".join(f"{k} {v}" for k, v in active.items()))
            if work["reach_index_leaves"]:
                print(f"     index build {sum(r['detail']['reach_index_us'] for r in rows) * 1e3 / work['reach_index_leaves']:.0f} "
                      f"ns a leaf")
            bins36[t.name][arm] = {
                "freeze": binned(rows, lambda r: r["work"]["freeze_reach_bodies"],
                                 lambda r: r["detail"]["freeze_reach_us"] - r["detail"]["reach_index_us"]),
                "thaw1": binned(rows, lambda r: r["work"]["reach_movers"] - r["work"]["freeze_reach_bodies"],
                                lambda r: r["detail"]["thaw_reach_us"],
                                keep=lambda r: r["work"]["thaw_reach_calls"] == 1),
            }
            found = designs(t / f"{arm}-1")
            if found:
                load[t.name][arm] = found
                big = max(found, key=lambda d: d["us"])
                print(f"     Designs::of at load: {len(found)} calls, {sum(d['us'] for d in found) / 1e3:.1f} ms in all; "
                      f"the costliest {big['us'] / 1e3:.2f} ms ({big['sets']} sets, {big['chunks']} chunks, "
                      f"largest {big['largest']})")
    print("\n== effects, a - (m + m2) / 2 per trajectory, against the spread |m - m2|; WINS = the alternative")
    names = list(next(iter(per.values()))["m"].keys())
    for k in names:
        if k == "thaw_bodies":
            continue
        effects = [per[t]["a"][k] - (per[t]["m"][k] + per[t]["m2"][k]) / 2 for t in per]
        spreads = [abs(per[t]["m"][k] - per[t]["m2"][k]) for t in per]
        base = [(per[t]["m"][k] + per[t]["m2"][k]) / 2 for t in per]
        print(f"  {k:20} {verdict(effects, spreads):5} effect " + " / ".join(f"{e:+9.2f}" for e in effects)
              + "  spread " + " / ".join(f"{s:8.2f}" for s in spreads)
              + "  base " + " / ".join(f"{b:9.2f}" for b in base) + " us")
    if all(len(load[t]) == len(ARMS) for t in load):
        totals = {t: {arm: sum(d["us"] for d in load[t][arm]) for arm in ARMS} for t in load}
        effects = [totals[t]["a"] - (totals[t]["m"] + totals[t]["m2"]) / 2 for t in totals]
        spreads = [abs(totals[t]["m"] - totals[t]["m2"]) for t in totals]
        print(f"  {'designs_at_load_us':20} {verdict(effects, spreads):5} effect "
              + " / ".join(f"{e:+9.0f}" for e in effects) + "  spread " + " / ".join(f"{s:8.0f}" for s in spreads)
              + "  base " + " / ".join(f"{(totals[t]['m'] + totals[t]['m2']) / 2:9.0f}" for t in totals)
              + " us, summed over each load's designs")
    print("\n== destruction-36: reach dispatch by bodies (bin upper edge): ticks, m / m2 / a us per tick")
    for which in ("freeze", "thaw1"):
        print(f"  {which}:")
        edges = sorted({e for t in bins36 for arm in ARMS for e in bins36[t][arm][which]})
        for e in edges:
            cells, effects, spreads = [], [], []
            for t in bins36:
                got = [bins36[t][arm][which].get(e) for arm in ARMS]
                if any(g is None for g in got):
                    cells.append("-")
                    continue
                (n, m), (_, a), (_, m2) = got
                effects.append(a - (m + m2) / 2)
                spreads.append(abs(m - m2))
                cells.append(f"{n:5} {m:8.1f} {m2:8.1f} {a:8.1f}")
            flag = verdict(effects, spreads) if len(effects) == len(bins36) else "n/a"
            print(f"    <= {e:>10} {flag:5} | " + " | ".join(cells))


if __name__ == "__main__":
    main(Path(sys.argv[1]))
