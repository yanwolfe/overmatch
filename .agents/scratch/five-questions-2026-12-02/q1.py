"""q1.py CACHE_DIR DRIVE_DIR... : the narrow phase's parallelism in E3's slow and fast 10 s bins
(question 1 of `hosted-profile-five-questions-2026-12-02.md`). Game state only.

A bin is slow when its CPUs busy (tick CPU over tick wall, the recorder's) is under 1.38, the
re-run's split. Per class: the recorder's narrow phase; per server thread, the narrow phase's CPU a
tick (samples in a chain that passes Avian's narrow phase, cut at the task boundary, not waiting)
and its waits inside that phase; and at each instant one CPU spends on the narrow phase, what the
other CPU does (samples paired across the two CPUs within one period, perf_read's rule).
"""

from __future__ import annotations

import collections
import re
import statistics
import sys
from pathlib import Path

from perfcache import Drive

BIN_S = 10.0
SLOW_BUSY = 1.38
GROUND = re.compile(r"avian_ext::solid_ground::contacts @src/avian_ext/solid_ground")


def label(d: Drive, tid: int, workers: dict[int, str]) -> str:
    if tid == d.server_pid:
        return "main"
    return workers.get(tid, f"tid+{tid - d.server_pid}")


def state(d: Drive, i: int) -> str:
    """One CPU's state at a sample."""
    if d.is_idle(i):
        return "idle (no thread on the CPU)"
    if not d.is_server(i):
        return f"another process: {d.samples[i][0]}"
    if d.waiting(i):
        return "server thread waiting inside the narrow phase" if d.in_narrow(i) else \
            "server thread waiting elsewhere (" + d.owner(i).split("(")[0].strip() + ")"
    if d.in_narrow(i):
        return "narrow phase"
    return "server, other work: " + d.owner(i)


def main() -> int:
    cache_dir = Path(sys.argv[1])
    for folder in sys.argv[2:]:
        d = Drive(Path(folder), cache_dir)
        period = 1.0 / (len(d.by_cpu[d.cpus[0]]) / (d.samples[-1][4] - d.samples[0][4]))
        dt = d.dt
        bin_of = [int((r["tick"] - 1) * dt // BIN_S) for r in d.rows]
        bins: dict[int, list[int]] = collections.defaultdict(list)
        for k, b in enumerate(bin_of):
            bins[b].append(k)
        slow_bin = {}
        for b, ks in bins.items():
            busy = sum(d.rows[k]["tick_cpu_us"] for k in ks) / sum(d.rows[k]["tick_us"] for k in ks)
            slow_bin[b] = busy < SLOW_BUSY
        # The first bin holds the clients' connect and the first contacts: left out, as no pile is there.
        cls = {k: ("slow" if slow_bin[bin_of[k]] else "fast") for k in range(len(d.rows)) if bin_of[k] > 0}
        workers = {}
        for tid in sorted({s[2] for s in d.samples if s[1] == d.server_pid and s[2] != d.server_pid}):
            workers[tid] = f"{d.samples[next(i for i, s in enumerate(d.samples) if s[2] == tid)][0]}#{len(workers)}"
        print(f"== {Path(folder).parent.name}/{Path(folder).name}: {len(d.samples)} samples on CPUs {d.cpus}, "
              f"period {period * 1e3:.3f} ms; zero moved {d.shift * 1e3:+.2f} ms; server threads seen: "
              + ", ".join(workers.values()))
        print("slow bins (sim s): " + ", ".join(f"{b * BIN_S:.0f}" for b in sorted(bins) if b > 0 and slow_bin[b]))
        for name in ("fast", "slow"):
            ks = [k for k, c in cls.items() if c == name]
            rows = [d.rows[k] for k in ks]
            n = len(rows)
            np_wall = statistics.fmean(r["avian"]["narrow_phase_us"] for r in rows) / 1e3
            pairs = statistics.fmean(r["avian"]["pairs"] for r in rows)
            print(f"\n-- {name}: {n} ticks; tick {statistics.fmean(r['tick_us'] for r in rows) / 1e3:.2f} ms, CPUs busy "
                  f"{sum(r['tick_cpu_us'] for r in rows) / sum(r['tick_us'] for r in rows):.3f}; narrow phase "
                  f"{np_wall:.2f} ms wall (recorder) over {pairs:.0f} pairs, {np_wall * 1e3 / pairs:.3f} us a pair; "
                  f"touching {statistics.fmean(r['avian']['touching_pairs'] for r in rows):.0f}; largest island "
                  f"{statistics.fmean(r['contacts']['islands']['largest_awake_pieces'] for r in rows):.0f}; awake "
                  f"{statistics.fmean(r['awake'] for r in rows):.0f}")
            kset = set(ks)
            inside = [i for i in range(len(d.samples)) if (k := d.tick_of(i)) is not None and k in kset]
            per_thread = collections.Counter()
            waits = collections.Counter()
            for i in inside:
                if not d.is_server(i):
                    continue
                who = label(d, d.samples[i][2], workers)
                if d.in_narrow(i):
                    (waits if d.waiting(i) else per_thread)[who] += 1
            total_np = sum(per_thread.values())
            print(f"   narrow phase, CPU ms a tick by thread (samples): " + ", ".join(
                f"{w} {c * period * 1e3 / n:.2f} ({c})" for w, c in per_thread.most_common())
                + f"; all {total_np * period * 1e3 / n:.2f} ({total_np}); CPU over wall {total_np * period * 1e3 / n / np_wall:.2f}")
            print(f"   waiting inside the narrow phase, ms a tick by thread (samples): " + ", ".join(
                f"{w} {c * period * 1e3 / n:.2f} ({c})" for w, c in waits.most_common()))
            # Paired instants, from the first CPU's samples.
            c0, c1 = d.cpus[0], d.cpus[1]
            other_when_np = collections.Counter()
            who_alone = collections.Counter()
            both = 0
            np_instants = 0
            for i in inside:
                if d.samples[i][3] != c0:
                    continue
                j = d.nearest_other(i, c1)
                if abs(d.samples[j][4] - d.samples[i][4]) > 1.5 * period:
                    continue
                si, sj = state(d, i), state(d, j)
                if si == "narrow phase" or sj == "narrow phase":
                    np_instants += 1
                    if si == sj == "narrow phase":
                        both += 1
                        other_when_np["narrow phase (both CPUs)"] += 1
                    else:
                        npi, oth = (i, sj) if si == "narrow phase" else (j, si)
                        who_alone[label(d, d.samples[npi][2], workers)] += 1
                        other_when_np[oth] += 1
            print(f"   instants with a CPU in the narrow phase: {np_instants} ({np_instants * period * 1e3 / n:.2f} ms a "
                  f"tick); both CPUs in it {100 * both / max(1, np_instants):.1f} %")
            print("   the other CPU meanwhile, % of those instants (ms a tick):")
            for what, c in other_when_np.most_common(14):
                print(f"     {100 * c / np_instants:5.1f} % ({c * period * 1e3 / n:5.2f} ms)  {what}")
            print("   the thread in the narrow phase when only one is: " + ", ".join(
                f"{w} {100 * c / max(1, sum(who_alone.values())):.1f} %" for w, c in who_alone.most_common()))
            # Per tick: the narrow phase's samples on main and on the workers, and how long the
            # workers run on after main's last narrow-phase sample (the tail a worker runs alone).
            last = collections.defaultdict(dict)
            for i in inside:
                if d.is_server(i) and d.in_narrow(i) and not d.waiting(i):
                    k = d.tick_of(i)
                    side = "main" if d.samples[i][2] == d.server_pid else "worker"
                    last[k][side] = max(last[k].get(side, 0.0), d.samples[i][4])
            # What each side's narrow-phase work is: the ground contact source, or the rest.
            kinds = collections.Counter()
            for i in inside:
                if d.is_server(i) and d.in_narrow(i) and not d.waiting(i):
                    side = "main" if d.samples[i][2] == d.server_pid else "workers"
                    ground = any(GROUND.search(d.table[f]) for f in d.cut(i))
                    kinds[(side, "ground contacts (avian_ext::solid_ground::contacts)" if ground else
                           "the rest (pair checks, parry manifolds, matching)")] += 1
            print("   narrow-phase CPU ms a tick by side and kind: " + "; ".join(
                f"{side} {kind} {c * period * 1e3 / n:.2f} ({c})" for (side, kind), c in sorted(kinds.items())))
            tails = [v["worker"] - v["main"] for v in last.values() if "main" in v and "worker" in v]
            print(f"   ticks with narrow-phase samples on main and a worker {len(tails)} of {n}; the workers' last "
                  f"sample less main's last: mean {statistics.fmean(tails) * 1e3:+.2f} ms, median "
                  f"{statistics.median(tails) * 1e3:+.2f} ms, 4 ms or more in {100 * sum(t >= 4e-3 for t in tails) / len(tails):.0f} % "
                  f"of them (sampled every {period * 1e3:.1f} ms)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
