"""fell.py WORKLOAD DRIVE_DIR...: drives whose recorder fells houses (E1, the off-plan run, E2), one
block per drive. Game state only. Estimators: `capread.py`; besides them:

- the felling tick of an event at `at_s` is recorder tick round(at_s / dt) + 1 (tick 321 at 10 s);
- seconds to zero awake run from the event's time to the last tick with an awake piece before the
  next event (or the end), on the simulated clock, from the tick rows;
- a house's pieces are its awake, sleeping and frozen pieces at the last stats line (the recorder's
  per-construction counts); its awake span is the stats lines' first to last with an awake piece;
- a quiet window is a run of at least 160 ticks (5 s) with no awake piece; its tick is the median.
"""

from __future__ import annotations

import json
import statistics
import sys
from pathlib import Path

import capread as c


def quiet_windows(rows: list[dict]) -> list[list[dict]]:
    out, run = [], []
    for r in rows:
        if r["awake"] == 0:
            run.append(r)
        else:
            if len(run) >= 160:
                out.append(run)
            run = []
    if len(run) >= 160:
        out.append(run)
    return out


def main() -> int:
    workload = json.loads(Path(sys.argv[1]).read_text())
    events = sorted(e["at_s"] for e in workload["events"])
    names = [n for e in sorted(workload["events"], key=lambda e: e["at_s"]) for n in e["instances"]]
    for folder in sys.argv[2:]:
        d = c.Drive(Path(folder))
        rows, res = d.rows, d.result
        by_tick = {r["tick"]: r for r in rows}
        w = c.whole(rows)
        lag = d.lag_ms()
        wall = rows[-1]["elapsed_s"] - rows[0]["elapsed_s"]
        sim = (rows[-1]["tick"] - rows[0]["tick"]) * d.dt
        idle = c.idle_us(rows)
        print(f"== {d.name}: {'VALID' if res['valid'] else 'INVALID ' + str(res['invalid'])}; {w['ticks']} ticks")
        print(f"whole: mean {w['mean']:.2f} p50 {w['p50']:.2f} p99 {w['p99']:.2f} max {w['max']:.2f} ms; late "
              f"{w['late']} ({w['late_pct']:.2f} %), longest {w['longest']}; CPUs busy {w['busy']:.3f}")
        print(f"ticks a wall second {(len(rows) - 1) / wall:.2f}; simulated {sim:.1f} s in {wall:.1f} s; lag worst "
              f"{max(lag):.0f} ms at sim {d.sim_s(rows[lag.index(max(lag))]):.1f} s, end {lag[-1]:.0f} ms")
        pre = d.window(events[0] - 3, events[0])
        print(f"3 s to the first felling: {len(pre)} ticks, mean {c.mean(pre, lambda r: r['tick_us']) / 1e3:.3f} ms, "
              f"median {statistics.median(r['tick_us'] for r in pre) / 1e3:.3f}")
        print(f"peak awake {max(r['awake'] for r in rows)}; loose at end {res['loose']['end']}; idle median "
              f"{idle / 1e3 if idle else float('nan'):.3f} ms; p above idle "
              f"{c.p_above_idle(rows, idle) or float('nan'):.1f} us")
        for k, at in enumerate(events):
            felling = round(at / d.dt) + 1
            nxt = events[k + 1] if k + 1 < len(events) else float("inf")
            after = [r for r in rows if r["tick"] >= felling and d.sim_s(r) < nxt]
            awake = [r for r in after if r["awake"] > 0]
            last = awake[-1] if awake else None
            zero_s = (last["tick"] - felling + 1) * d.dt if last else 0.0
            fall = [r for r in after if last and r["tick"] <= last["tick"]]
            ft = by_tick.get(felling)
            near = max((by_tick[t] for t in range(felling - 2, felling + 3) if t in by_tick), key=lambda r: r["tick_us"])
            line = (f"felling {k + 1} at {at:.0f} s (tick {felling}): tick {ft['tick_us'] / 1e3 if ft else float('nan'):.1f} ms "
                    f"(heaviest within 2 ticks: {near['tick_us'] / 1e3:.1f} at tick {near['tick']}); peak awake "
                    f"{max((r['awake'] for r in after), default=0)}; to zero awake {zero_s:.2f} s")
            if fall:
                line += (f"; fall window {len(fall)} ticks, mean {c.mean(fall, lambda r: r['tick_us']) / 1e3:.2f}, p99 "
                         f"{c.pct([r['tick_us'] / 1e3 for r in fall], 99):.2f} ms, late {sum(map(c.is_late, fall))}, "
                         f"CPUs busy {c.busy(fall):.3f}")
            print(line)
        # The freeze ticks: a tick whose frozen count rises is not in the rows; the publication phase's
        # spike marks it. Listed: ticks over 2.5x the idle median outside the first second of a felling.
        fellings = {round(at / d.dt) + 1 + j for at in events for j in range(32)}
        spikes = [r for r in rows if idle and r["tick_us"] > 2.5 * idle and r["awake"] == 0 and r["tick"] not in fellings]
        for r in spikes[:20]:
            print(f"  quiet spike tick {r['tick']} sim {d.sim_s(r):.2f} s: {r['tick_us'] / 1e3:.1f} ms, publication_ecs "
                  f"{r['phases_us'].get('publication_ecs_us', 0) / 1e3:.1f} ms")
        tl = d.targets()
        end = tl[-1][1]
        print("houses (pieces at the end = awake + sleeping + frozen; falls; awake span on the stats lines, sim s):")
        for n in names:
            t = end[n]
            span = [s for s, ts in tl if ts[n]["awake"] > 0]
            print(f"  {n}: pieces {t['awake'] + t['sleeping'] + t['frozen']} (frozen {t['frozen']}, sleeping "
                  f"{t['sleeping']}, awake {t['awake']}); falls {t['falls']}; awake "
                  f"{(f'{span[0]:.1f}-{span[-1]:.1f}') if span else 'never'}")
        piles = max(sum(1 for n in names if ts[n]["awake"] > 0) for _, ts in tl)
        print(f"most houses awake at once (stats lines): {piles}")
        qs = quiet_windows(rows)
        print(f"quiet windows ({len(qs)}): " + ", ".join(
            f"{d.sim_s(q[0]):.0f}-{d.sim_s(q[-1]):.0f} s {statistics.median(r['tick_us'] for r in q) / 1e3:.3f}" for q in qs))
        if len(events) > 2 and len(qs) >= 3:
            # Window k (k >= 1) follows felling k: felled houses = the events before its start.
            xs = [sum(1 for at in events if at < d.sim_s(q[0])) for q in qs]
            ys = [statistics.median(r["tick_us"] for r in q) for q in qs]
            xm, ym = statistics.fmean(xs), statistics.fmean(ys)
            slope = sum((x - xm) * (y - ym) for x, y in zip(xs, ys)) / sum((x - xm) ** 2 for x in xs)
            print(f"quiet tick against felled houses, least squares over {len(qs)} windows: {slope:.1f} us a house; "
                  f"first {ys[0] / 1e3:.3f} ms, last {ys[-1] / 1e3:.3f} ms ({100 * (ys[-1] / ys[0] - 1):+.0f} %)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
