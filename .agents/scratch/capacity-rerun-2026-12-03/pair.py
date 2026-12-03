"""pair.py WORKLOAD_DIR [LO_S HI_S [BASE,ARM...]]: a session's drives of one workload, by arm
(`<arm>-<n>`): each drive's tick over the window (the whole observation by default), then each named
arm less the base arm by round (default `pre,main`), and whether they step one world
(`drive_price.WORLD_FIELDS`, first differing tick). Game state only. Rounds pair by the drive's
recorded round."""

import statistics
import sys
from pathlib import Path

import capread as c
from drive_price import world

folder = Path(sys.argv[1])
lo, hi = (float(sys.argv[2]), float(sys.argv[3])) if len(sys.argv) > 3 else (0.0, float("inf"))
base, *arms = sys.argv[4].split(",") if len(sys.argv) > 4 else ("pre", "main")
drives = {}
for sub in sorted(folder.iterdir()):
    d = c.Drive(sub)
    rows = d.window(lo, hi)
    w = c.whole(rows)
    drives[(d.result["arm"], d.result["round"])] = (d, w)
    stages = {k: c.mean(rows, lambda r, k=k: r["phases_us"][k]) / 1e3 for k in ("physics_step_us", "driving_us")}
    print(f"{d.name} (round {d.result['round']}): {'VALID' if d.result['valid'] else 'INVALID'}; {w['ticks']} ticks; mean "
          f"{w['mean']:.3f} p99 {w['p99']:.3f} max {w['max']:.2f} ms; late {w['late']}; CPUs busy {w['busy']:.3f}; step "
          f"{stages['physics_step_us']:.3f}, narrow {c.mean(rows, lambda r: r['avian']['narrow_phase_us']) / 1e3:.3f}, belt "
          f"{c.mean(rows, lambda r: r['belt_contacts_us']) / 1e3:.3f}, driving {stages['driving_us']:.3f} ms; awake mean "
          f"{c.mean(rows, lambda r: r['awake']):.1f}; pairs {c.mean(rows, lambda r: r['avian']['pairs']):.0f}")
rounds = sorted({r for _, r in drives})
for arm in arms:
    diffs = []
    for r in rounds:
        if (base, r) in drives and (arm, r) in drives:
            a, b = drives[(base, r)][1]["mean"], drives[(arm, r)][1]["mean"]
            diffs.append(b - a)
            print(f"round {r}: {arm} - {base} = {b - a:+.3f} ms ({100 * (b / a - 1):+.1f} %)")
    if diffs:
        print(f"{arm} - {base}, mean of the rounds' differences {statistics.fmean(diffs):+.3f} ms")
    for r in rounds:
        if (base, r) in drives and (arm, r) in drives:
            tb = {x["tick"]: x for x in drives[(base, r)][0].rows}
            ta = {x["tick"]: x for x in drives[(arm, r)][0].rows}
            common = sorted(set(tb) & set(ta))
            differ = [t for t in common if world(tb[t]) != world(ta[t])]
            print(f"round {r}: {base} and {arm} differ on {len(differ)} of {len(common)} common ticks; first "
                  f"{differ[0] if differ else 'none'}")
