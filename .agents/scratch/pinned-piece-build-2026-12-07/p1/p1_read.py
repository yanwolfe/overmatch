"""P1's reading of the throw probe's THROWSUM lines against the build design's section 6 ranges:
python3 p1_read.py LOG... > p1-table.md

Per case (placement/size, over the nudges): the loaded rest's sink (mm), max over nudges, against
its resting overlap plus g/w^2 (the resting overlap read before the law first bears, else g/w^2
itself, 0.108 mm, DERIVED); loaded steps with no ground contact (a gap); the largest speed change
over a release step and the speed the piece leaves with, less the belt's in the pivot, against the
material ceiling F/sqrt(k m) (0.13, 0.10, 0.06 m/s for small, brick, block, DERIVED); the release
jump against v^2/(2 mu g) + 1 mm (mu 0.570); the peak spin while loaded (believable to about 11
rad/s at 5 m/s); the walk's time a step (us). Ends met are flagged."""
import json
import re
import sys

G_OVER_W2 = 0.108e-3  # g/omega^2 at 48 Hz against fixed matter (m, DERIVED)
CEILING = {"small": 0.13, "brick": 0.10, "block": 0.06}  # F/sqrt(k m) (m/s, DERIVED)
MU, G = 0.570, 9.81

rows = {}
for path in sys.argv[1:]:
    for line in open(path, errors="replace"):
        m = re.search(r"THROWSUM (\{.*\})\s*$", line)
        if m:
            row = json.loads(m.group(1))
            rows.setdefault(row["case"], []).append(row)

print("| case | nudges | sink max (mm) | bound (mm) | gap steps | release dv max (m/s) | leaves, less belt (m/s) | ceiling | jump max (mm) | jump bound (mm) | spin max (rad/s) | walk us mean / max | ends met |")
print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
for case in sorted(rows, key=lambda c: (c.split("/")[1], c)):
    runs = rows[case]
    size = case.split("/")[1]
    straight = case.startswith("straight")
    sink = max(r["sink_max"] for r in runs)
    rest = max((r["rest_sunk"] if r["rest_sunk"] is not None else G_OVER_W2) for r in runs)
    bound = rest + G_OVER_W2
    gaps = sum(r["gap_ticks"] for r in runs)
    releases = [x for r in runs for x in r["releases"]]
    dv = max((x["dv"] for x in releases), default=0.0)
    leave = max((x["v"] - (0.0 if straight else abs(x["belt"])) for x in releases), default=0.0)
    jump = max((x["jump"] for x in releases), default=0.0)
    vmax = max((x["v"] for x in releases), default=0.0)
    jump_bound = vmax ** 2 / (2 * MU * G) + 1e-3
    spin = max(r["spin_max"] for r in runs)
    walk_mean = sum(r["walk_us_mean"] for r in runs) / len(runs)
    walk_max = max(r["walk_us_max"] for r in runs)
    ends = []
    if gaps:
        ends.append("gap under it")
    if sink > rest + 1e-3:
        ends.append("sink 1 mm past rest")
    if dv > CEILING[size] or leave > CEILING[size]:
        ends.append("release past ceiling")
    if jump > jump_bound or (straight and jump > 1e-3):
        ends.append("jump past bound")
    if case.startswith("straight-5") and spin > 20:
        ends.append("spin tens of rad/s")
    print(f"| {case} | {len(runs)} | {sink * 1e3:.3f} | {bound * 1e3:.3f} | {gaps} | {dv:.3f} | {leave:.3f} | "
          f"{CEILING[size]:.2f} | {jump * 1e3:.1f} | {jump_bound * 1e3:.1f} | {spin:.2f} | "
          f"{walk_mean:.0f} / {walk_max:.0f} | {', '.join(ends) or '-'} |")
