"""e3.py DRIVE_DIR...: E3 (two tanks working through rubble for 600 s), one block per drive, then
the drives' 10 s bins side by side. Game state only. Estimators: `capread.py`."""

from __future__ import annotations

import statistics
import sys
from pathlib import Path

import capread as c


def main() -> int:
    drives = [c.Drive(Path(f)) for f in sys.argv[1:]]
    for d in drives:
        rows, res = d.rows, d.result
        w = c.whole(rows)
        idle = c.idle_us(rows)
        p = c.p_above_idle(rows, idle) if idle is not None else None
        lag = d.lag_ms()
        loaded = [r for r in rows if r["awake"] > 0]
        tank = [r["contacts"]["islands"]["awake_pieces_with_tank"] for r in loaded]
        win = [r for r in d.window(9, 30) if r["awake"] > 0]
        wall = rows[-1]["elapsed_s"] - rows[0]["elapsed_s"]
        sim = (rows[-1]["tick"] - rows[0]["tick"]) * d.dt
        print(f"== {d.name}: {'VALID' if res['valid'] else 'INVALID ' + str(res['invalid'])}; {w['ticks']} ticks")
        print(f"whole: mean {w['mean']:.2f} p50 {w['p50']:.2f} p99 {w['p99']:.2f} max {w['max']:.2f} ms; late "
              f"{w['late']} ({w['late_pct']:.1f} %), longest {w['longest']}; CPUs busy {w['busy']:.3f}")
        print(f"ticks a wall second {(len(rows) - 1) / wall:.2f}; simulated {sim:.1f} s in {wall:.1f} s wall; lag end "
              f"{lag[-1]:.0f} ms, worst {max(lag):.0f} ms")
        print(f"awake: peak {max(r['awake'] for r in rows)}, end {rows[-1]['awake']}; in tank islands, mean while any "
              f"awake {statistics.fmean(tank):.1f} (per tank {statistics.fmean(tank) / 2:.1f}), peak {max(tank)}; "
              f"awake mean while any {statistics.fmean(r['awake'] for r in loaded):.1f}")
        print(f"idle tick median {idle / 1e3 if idle else float('nan'):.3f} ms; p above idle "
              f"{p if p else float('nan'):.1f} us; a working tank (mean - idle)/2 = "
              f"{(w['mean'] - idle / 1e3) / 2 if idle else float('nan'):.2f} ms")
        print(f"falls {res['falls']}; loose at end {res['loose']['end']}")
        if win:
            print(f"9-30 s, ticks with an awake piece: {len(win)}, mean {statistics.fmean(r['tick_us'] for r in win) / 1e3:.2f}"
                  f" p99 {c.pct([r['tick_us'] / 1e3 for r in win], 99):.2f} ms, awake {statistics.fmean(r['awake'] for r in win):.1f}")
        print(f"whole: narrow phase {c.mean(rows, lambda r: r['avian']['narrow_phase_us']) / 1e3:.2f} ms over "
              f"{c.mean(rows, lambda r: r['avian']['pairs']):.0f} pairs ({c.narrow_per_pair(rows):.3f} us a pair); solver "
              f"{c.mean(rows, c.solver_us) / 1e3:.2f} ms over {c.mean(rows, lambda r: r['avian']['constraints']):.0f} "
              f"constraints ({c.solver_per_constraint(rows):.3f} us each)")
        bins = c.bins(d)
        cls = {"slow": [], "fast": []}
        slow_bins = []
        for b, rs in sorted(bins.items()):
            if b == 0 or len(rs) < 100:
                continue
            k = "slow" if c.busy(rs) < c.SLOW_BUSY else "fast"
            cls[k].extend(rs)
            if k == "slow":
                slow_bins.append(b)
        print(f"slow bins ({len(slow_bins)} of {sum(1 for b, rs in bins.items() if b > 0 and len(rs) >= 100)}): "
              + ", ".join(f"{b * 10:.0f}" for b in slow_bins))
        for k, rs in cls.items():
            if not rs:
                print(f"  {k}: none")
                continue
            print(f"  {k}: {len(rs)} ticks, tick {c.mean(rs, lambda r: r['tick_us']) / 1e3:.2f} ms, late "
                  f"{100 * sum(map(c.is_late, rs)) / len(rs):.1f} %, CPUs busy {c.busy(rs):.3f}; narrow "
                  f"{c.mean(rs, lambda r: r['avian']['narrow_phase_us']) / 1e3:.2f} ms over "
                  f"{c.mean(rs, lambda r: r['avian']['pairs']):.0f} pairs ({c.narrow_per_pair(rs):.3f} us a pair); solver "
                  f"{c.solver_per_constraint(rs):.3f} us a constraint; awake {c.mean(rs, lambda r: r['awake']):.0f}; "
                  f"largest island {c.mean(rs, lambda r: r['contacts']['islands']['largest_awake_pieces']):.0f}")
        busy = [c.busy(rs) for b, rs in sorted(bins.items()) if b > 0 and len(rs) >= 100]
        npp = [c.narrow_per_pair(rs) for b, rs in sorted(bins.items()) if b > 0 and len(rs) >= 100]
        print(f"  bins: CPUs busy {min(busy):.3f}-{max(busy):.3f}; narrow us a pair {min(npp):.3f}-{max(npp):.3f}")
    print("\n10 s bins: sim s | per drive: tick ms, CPUs busy, narrow ms, pairs, us a pair, awake, tank-island awake, late %")
    allbins = [c.bins(d) for d in drives]
    for b in sorted(set().union(*allbins)):
        cells = []
        for bs in allbins:
            rs = bs.get(b)
            if not rs:
                cells.append("-")
                continue
            cells.append(f"{c.mean(rs, lambda r: r['tick_us']) / 1e3:5.2f} {c.busy(rs):.2f} "
                         f"{c.mean(rs, lambda r: r['avian']['narrow_phase_us']) / 1e3:5.2f} "
                         f"{c.mean(rs, lambda r: r['avian']['pairs']):5.0f} {c.narrow_per_pair(rs) or 0:.3f} "
                         f"{c.mean(rs, lambda r: r['awake']):4.0f} "
                         f"{c.mean(rs, lambda r: r['contacts']['islands']['awake_pieces_with_tank']):4.0f} "
                         f"{100 * sum(map(c.is_late, rs)) / len(rs):4.1f}")
        print(f"{b * 10:4.0f} | " + " | ".join(cells))
    return 0


if __name__ == "__main__":
    sys.exit(main())
