"""read.py WORKLOAD DRIVE_DIR...: hosted drives of one `match-30-rubble` workload, read for the
decision rule of `match-30-2026-12-22.md`, which owns the bar and the reasons. Game state only:
ticks of the game server, its loose building pieces and its tanks.

- Two windows, split SETTLE_S after the last house first has an awake piece: first contact, steady.
- "Without the census" takes `contact_census_us`, the recorder's own cost, out of a tick's wall time.
- Lag is how far the world falls behind its schedule inside a window: the largest rise of the ticks'
  stamps over simulated time above its lowest value so far. Without the census, each tick's census
  is taken out of the gap that ends at its stamp.
- A house is at work for at most the lesser of its tank's working share (the whole drive's,
  `drive_price.py` TANK STATES) and the share of the window's stats lines with one of its pieces awake.
- Threads busy is a stage's process CPU over its wall time. The CPU counts every thread of the
  process, background ones too, so it can overstate how far a stage is split, never understate it.
"""

from __future__ import annotations

import json
import math
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "capacity-rerun-2026-12-03"))
import capread as c  # noqa: E402
import drive_price  # noqa: E402
from collapse import ram_parts  # noqa: E402

# Resolution: E3's house tank turns about every 11 s (600 s over its 55 to 58 legs, MEASURED,
# `hosted-e3-repaired-2026-12-05/`), so this holds its first way in and out and the fall's settling.
SETTLE_S = 30.0


def bare_ms(row: dict) -> float:
    return (row["tick_us"] - row["contact_census_us"]) / 1e3


def lag_ms(rows: list[dict], census: bool) -> float:
    at = low = worst = 0.0
    for a, b in zip(rows, rows[1:]):
        at += (b["elapsed_s"] - a["elapsed_s"] - b["dt_s"]) * 1e3 - (0 if census else b["contact_census_us"] / 1e3)
        low = min(low, at)
        worst = max(worst, at - low)
    return worst


def houses(workload: dict) -> list[tuple[int, str]]:
    """Each named house and the spawn pose nearest it."""
    level = json.loads((c.ROOT / "assets/maps/kalinovo/level.json").read_text())
    at = {i["id"]: (i["translation"][0], i["translation"][2]) for i in level["instances"]}
    poses = workload["spawn_at_m"]
    return sorted((min(range(len(poses)), key=lambda k: math.dist(poses[k], at[name])), name)
                  for name in drive_price.targets(workload))


def window(name: str, rows: list[dict], mean_judged: bool) -> None:
    budget = rows[0]["dt_s"] * 1e3
    bar, late = drive_price.MEAN_TARGET_SHARE * budget, 2 * budget
    ticks, bare = [r["tick_us"] / 1e3 for r in rows], [bare_ms(r) for r in rows]
    over = [t > budget for t in ticks]
    mean, slow, lag = statistics.fmean(bare), sum(t > late for t in bare), lag_ms(rows, False)
    met = {f"mean at or under {bar:.2f}": mean <= bar} if mean_judged else {}
    met |= {f"no tick over {late:.1f}": not slow, f"lag at or under {late:.1f}": lag <= late}
    print(f"{name}, {rows[0]['elapsed_s']:.1f} to {rows[-1]['elapsed_s']:.1f} s, {len(rows)} ticks: "
          + "; ".join(f"{term} {'MET' if ok else 'NOT MET'}" for term, ok in met.items()))
    print(f"  tick ms, without the census | as recorded: mean {mean:.2f} | {statistics.fmean(ticks):.2f}; "
          + "; ".join(f"p{q} {c.pct(bare, q):.2f} | {c.pct(ticks, q):.2f}" for q in (50, 95, 99))
          + f"; max {max(bare):.2f} | {max(ticks):.2f}; over {late:.1f}: {slow} | {sum(t > late for t in ticks)}; "
          f"lag {lag:.1f} | {lag_ms(rows, True):.1f}")
    print(f"  over budget as recorded: {100 * sum(over) / len(rows):.1f} % of ticks, longest run {c.longest_run(over)}")


def stages(rows: list[dict]) -> None:
    print("stage, steady: wall ms a tick | CPU ms a tick | threads busy")
    walls = {**{k: statistics.fmean(r["phases_us"][k] for r in rows) for k in rows[0]["phases_us"]},
             **{k: statistics.fmean(r[k] for r in rows) for k in rows[0]["stages_cpu_us"]}}
    cpus = {k: statistics.fmean(r[field][k] for r in rows)
            for field in ("phases_cpu_us", "stages_cpu_us") for k in rows[0][field]}
    for name in sorted(walls, key=walls.get, reverse=True):
        if walls[name] >= 10:  # Resolution: a stage under 0.01 ms prints as zero.
            print(f"  {name.removesuffix('_us'):24} {walls[name] / 1e3:6.2f} | {cpus[name] / 1e3:6.2f} | "
                  f"{cpus[name] / walls[name]:.2f}")


def drive(workload: dict, folder: Path) -> None:
    d = c.Drive(folder)
    res = d.result
    print(f"== {d.name}, trajectory {res['trajectory']}: {'VALID' if res['valid'] else 'INVALID: ' + '; '.join(res['invalid'])}")
    if res["what"] != workload["what"]:
        raise SystemExit(f"{folder} is a drive of another workload: {res['what']}")
    unmet = [name for name, awake in res["awake_s"].items() if awake is None]
    if unmet:
        print(f"no verdict: no piece of {', '.join(unmet)} was ever awake, so the first contact has no end")
        return
    split = max(awake[0] for awake in res["awake_s"].values()) + SETTLE_S
    steady = [r for r in d.rows if r["elapsed_s"] > split]
    window("first contact", [r for r in d.rows if r["elapsed_s"] <= split], mean_judged=False)
    window("steady", steady, mean_judged=True)

    lines = [p for p in res["series"] if p["at_s"] > split]
    at_work = 0.0
    for pose, name in houses(workload):
        tank = res["tanks_driven"][pose]
        awake = [p["targets"][name]["awake"] for p in lines]
        share = 100 * sum(n > 0 for n in awake) / len(awake)
        at_work += min(tank["working_pct"], share) / 100
        print(f"  {name}, pose {pose}: tank working {tank['working_pct']:.1f} %, held {tank['held_pct']:.1f} %, away "
              f"{tank['away_pct']:.1f} %, pace {tank['pace']:.2f}, legs {tank['legs']}; pieces awake on {share:.1f} % "
              f"of steady lines, mean {statistics.fmean(awake):.0f}; chunks fallen {res['falls'][name]}")
    print(f"tanks at work in rubble, steady: at most {at_work:.1f} of {len(res['falls'])}")
    stages(steady)
    late = [r for r in d.rows if r["tick_us"] > 2 * r["dt_s"] * 1e6]
    print(f"every tick over two budgets as recorded: {len(late)}")
    for r in late:
        parts = ram_parts(r)
        led = max(parts, key=parts.get)
        print(f"  tick {r['tick']} at {r['elapsed_s']:.2f} s ({'first contact' if r['elapsed_s'] <= split else 'steady'}): "
              f"{r['tick_us'] / 1e3:.2f} ms, {bare_ms(r):.2f} without the census; led by {led}, {parts[led] / 1e3:.2f} ms")


def main() -> None:
    workload = drive_price.load(Path(sys.argv[1]))
    for folder in sys.argv[2:]:
        drive(workload, Path(folder))
        print()


if __name__ == "__main__":
    main()
