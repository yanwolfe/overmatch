"""w5.py DRIVE_DIR...: the two standard price drives, junction-and-house-rubble and house-and-hall,
one block per drive. Game state only. Estimators: `capread.py`; besides them:

- the loaded window is the hz32 report's: 9 to 30 simulated s, the ticks with an awake piece;
- the hall's fall is read on ticks 685 to 692 (the eight the 2 December re-run and the five-questions
  profile read, 21.38 to 21.59 s), with the world counts that say whether they are the same eight
  (awake 207, pairs 3,423, touching 730, 6.75 solve columns, 36.6 factorization attempts, 1.91 M
  failed-factorization operations, 27.5 colliders added, all means over the eight), and on the
  eight consecutive ticks of this drive whose tick total is largest;
- the structure solve is the recorder's `structure_us` stage (wall) and its `stages_cpu_us` entry.
"""

from __future__ import annotations

import statistics
import sys
from pathlib import Path

import capread as c

SAME_EIGHT = range(685, 693)


def work(r: dict, name: str) -> float:
    return r.get("work", {}).get(name, float("nan"))


def eight(d: c.Drive, ticks: list[dict], label: str) -> None:
    m = lambda f: statistics.fmean(f(r) for r in ticks)  # noqa: E731
    cpu = lambda r, k: r["stages_cpu_us"].get(k, float("nan"))  # noqa: E731
    print(f"  {label}: ticks {ticks[0]['tick']}-{ticks[-1]['tick']} (sim {d.sim_s(ticks[0]):.2f}-{d.sim_s(ticks[-1]):.2f} s)")
    print(f"    tick {m(lambda r: r['tick_us']) / 1e3:.2f} ms, late {sum(map(c.is_late, ticks))} of 8, CPUs busy "
          f"{c.busy(ticks):.3f}; structure {m(lambda r: r['structure_us']) / 1e3:.2f} wall / "
          f"{m(lambda r: cpu(r, 'structure_us')) / 1e3:.2f} CPU ms; seam pricing bound {m(lambda r: r['bound_us']) / 1e3:.2f} "
          f"wall / {m(lambda r: cpu(r, 'bound_us')) / 1e3:.2f} CPU ms; physics_step phase "
          f"{m(lambda r: r['phases_us']['physics_step_us']) / 1e3:.2f} ms; narrow {m(lambda r: r['avian']['narrow_phase_us']) / 1e3:.2f} ms")
    print(f"    awake {m(lambda r: r['awake']):.1f}; pairs {m(lambda r: r['avian']['pairs']):.0f} / touching "
          f"{m(lambda r: r['avian']['touching_pairs']):.0f}; solve columns {m(lambda r: work(r, 'structure_solve_columns')):.2f}; "
          f"factor attempts {m(lambda r: work(r, 'factor_attempts')):.2f}; failed ops "
          f"{m(lambda r: work(r, 'factor_failed_ops')) / 1e6:.3f} M; ordering builds "
          f"{m(lambda r: work(r, 'factor_ordering_builds')):.2f}; colliders added {m(lambda r: work(r, 'colliders_added')):.2f}")
    extra = {k: m(lambda r, k=k: work(r, k)) for k in sorted(ticks[0].get("work", {})) if "stiff" in k or "block" in k}
    if extra:
        print("    " + ", ".join(f"{k} {v:.1f}" for k, v in extra.items()))


def main() -> int:
    for folder in sys.argv[1:]:
        d = c.Drive(Path(folder))
        rows, res = d.rows, d.result
        w = c.whole(rows)
        lag = d.lag_ms()
        win = [r for r in d.window(9, 30) if r["awake"] > 0]
        print(f"== {d.name}: {'VALID' if res['valid'] else 'INVALID ' + str(res['invalid'])}; {w['ticks']} ticks")
        print(f"whole: mean {w['mean']:.2f} p99 {w['p99']:.2f} max {w['max']:.2f} ms; late {w['late']} "
              f"({w['late_pct']:.2f} %); CPUs busy {w['busy']:.3f}; lag worst {max(lag):.0f} end {lag[-1]:.0f} ms")
        if win:
            print(f"loaded 9-30 s: {len(win)} ticks, mean {c.mean(win, lambda r: r['tick_us']) / 1e3:.2f} p99 "
                  f"{c.pct([r['tick_us'] / 1e3 for r in win], 99):.2f} ms, late {sum(map(c.is_late, win))} "
                  f"({100 * sum(map(c.is_late, win)) / len(win):.1f} %), awake {c.mean(win, lambda r: r['awake']):.1f}; "
                  f"structure {c.mean(win, lambda r: r['structure_us']) / 1e3:.2f} ms, bound "
                  f"{c.mean(win, lambda r: r['bound_us']) / 1e3:.2f} ms, CPUs busy {c.busy(win):.3f}")
        at = {round(d.sim_s(r)): r["awake"] for r in rows}
        print("awake at 10/20/30/40/50 s: " + " / ".join(str(at.get(s, "-")) for s in (10, 20, 30, 40, 50)))
        print(f"peak awake {max(r['awake'] for r in rows)}; falls {res['falls']}; loose at end {res['loose']['end']}")
        by_tick = {r["tick"]: r for r in rows}
        same = [by_tick[t] for t in SAME_EIGHT if t in by_tick]
        if len(same) == 8:
            eight(d, same, "ticks 685-692")
        best = max(range(len(rows) - 7), key=lambda k: sum(r["tick_us"] for r in rows[k:k + 8]))
        eight(d, rows[best:best + 8], "the eight consecutive heaviest")
        best = max(range(len(rows) - 7), key=lambda k: sum(r["structure_us"] for r in rows[k:k + 8]))
        eight(d, rows[best:best + 8], "the eight consecutive with the largest structure solve")
        solving = [r for r in rows if work(r, "factor_attempts") > 0]
        if solving:
            print(f"  ticks with a factorization: {len(solving)}; structure {c.mean(solving, lambda r: r['structure_us']) / 1e3:.2f} ms "
                  f"a tick; {sum(r['structure_us'] for r in solving) / sum(work(r, 'factor_attempts') for r in solving):.1f} us "
                  f"an attempt; attempts {c.mean(solving, lambda r: work(r, 'factor_attempts')):.1f}, columns "
                  f"{c.mean(solving, lambda r: work(r, 'structure_solve_columns')):.2f} a tick")
    return 0


if __name__ == "__main__":
    sys.exit(main())
