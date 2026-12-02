"""q2.py SESSION_OUT : a spinning third thread beside the server during the hall's fall (question 2
of `hosted-profile-five-questions-2026-12-02.md`). Game state only.

The session's hall drives: `hall-off` (no spinner) and `hall-other`, `hall-batch`, `hall-idle`
(`OVERMATCH_SPIN=<policy>:14`: a thread that, from the end of each tick's structure stage to the
next tick's, spins until it has had 14 ms of its own CPU, under that scheduling policy). Per drive
and window, the means a tick of: the tick; Avian's step (the `physics_step` phase); the seam's
pricing (`bound_us`, wall and CPU); the structure solve; and the spinner's counters: its CPU over
its window and inside the step, the wait from its wake to its first run, its shortfall against the
quota, and how often it finished. The tick's CPU is the process's, so it holds the spinner's.
Every CPU figure but the spinner's is the process's clock (`cost::clock`, CLOCK_PROCESS_CPUTIME_ID),
so it holds the spinner's too; the server's share inside the step is the process's less the
spinner's (its probe brackets the step from after `Prepare` to before `Writeback`, slightly wider
than the step phase and the seam it is set against). The step phase is debited the seam's leaf
bracket (`cost::phases`), so "step with the seam" adds the two. Idle core-ms beside the step: two
cores times its wall, less the process CPU in it.
Windows: the shared world, ticks 490 to 535 (every drive equal to the base up to 535), and its
heaviest stretch 521 to 535; the fall's eight ticks 685 to 692; the fall, ticks 640 to 760; quiet,
ticks 1,400 to 1,900 (the hall at rest, the tanks driving on).
"""

from __future__ import annotations

import gzip
import json
import statistics
import sys
from pathlib import Path

WINDOWS = (("shared world, ticks 490-535", 490, 535), ("its heaviest, ticks 521-535", 521, 535),
           ("fall's eight ticks 685-692", 685, 692), ("the fall, ticks 640-760", 640, 760),
           ("quiet, ticks 1400-1900", 1400, 1900))


def rows_of(folder: Path):
    return {t["tick"]: t for line in json.load(gzip.open(folder / "ticks.json.gz", "rt")) for t in line["ticks"]}


def main() -> int:
    out = Path(sys.argv[1])
    for arm in ("hall-off", "hall-other", "hall-batch", "hall-idle"):
        for folder in sorted((out / arm).iterdir()):
            rows = rows_of(folder)
            print(f"== {arm}/{folder.name}")
            for title, lo, hi in WINDOWS:
                rs = [rows[k] for k in range(lo, hi + 1) if k in rows]
                m = lambda f: statistics.fmean(f(r) for r in rs)  # noqa: E731
                w = lambda k: m(lambda r: r["work"].get(k, 0))  # noqa: E731
                windows = w("spin_windows")
                line = (f"   {title}: tick {m(lambda r: r['tick_us']) / 1e3:.2f} ms (CPU {m(lambda r: r['tick_cpu_us']) / 1e3:.2f}); "
                        f"over budget {sum(r['tick_us'] > 31250 for r in rs)} of {len(rs)}; step with the seam "
                        f"{m(lambda r: r['phases_us']['physics_step_us'] + r['bound_us']) / 1e3:.2f} "
                        f"(phase {m(lambda r: r['phases_us']['physics_step_us']) / 1e3:.2f}, narrow {m(lambda r: r['avian']['narrow_phase_us']) / 1e3:.2f}); "
                        f"seam wall {m(lambda r: r['bound_us']) / 1e3:.2f} CPU {m(lambda r: r['stages_cpu_us']['bound_us']) / 1e3:.2f}; "
                        f"structure {m(lambda r: r['structure_us']) / 1e3:.2f}")
                step_wall = m(lambda r: r["phases_us"]["physics_step_us"] + r["bound_us"]) / 1e3
                step_cpu = m(lambda r: r["phases_cpu_us"]["physics_step_us"] + r["stages_cpu_us"]["bound_us"]) / 1e3
                line += (f"\n      step with the seam: process CPU {step_cpu:.2f} ms, of it the server's {step_cpu - w('spin_step_cpu_us') / 1e3:.2f}; "
                         f"idle core-ms beside it {2 * step_wall - step_cpu:.2f}")
                if windows:
                    ran = windows - w("spin_never_ran")
                    line += (f"\n      spinner: windows {windows:.2f} a tick, never ran {w('spin_never_ran'):.3f}; window "
                             f"{w('spin_window_us') / 1e3:.2f} ms; CPU {w('spin_cpu_us') / 1e3:.2f} ms, of it in the step "
                             f"{w('spin_step_cpu_us') / 1e3:.2f} (step wall by the probe {w('spin_step_us') / 1e3:.2f}); first run "
                             f"{w('spin_wake_us') / max(ran, 1e-9) / 1e3:.3f} ms after its wake; short of 14 ms by "
                             f"{w('spin_short_us') / 1e3:.2f}; finished in {100 * sum(r['work'].get('spin_done_us', 0) > 0 for r in rs) / len(rs):.0f} % "
                             f"of ticks")
                print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
