"""The board probe's runs (the game's track physics on loose building pieces, game state only).

board_table.py summary <label> <board.jsonl>
board_table.py ticks <label> <board.jsonl> <phase> [<first tick> <last tick>]

summary: one markdown row per run. Windows: phases 1, 1b and 2 over their 4 s parked; phase 3 over
its 2 s at rest (ticks 0 to 63) and its pivot (64 to 319). BELT is the pivot's belt speed,
0.236 m/s (MEASURED by the landing probe and here), the yardstick for every phase. Each parked or
rest window is also read from tick SPAWN on: the probe lays the piece under a run that already
presses where it lies, so the run's whole law arrives in the first step, the same in every arm.
ticks: one line per tick of each run of a phase ("1", "1b", "2", "3"), optionally a tick range.
"""
import json
import sys

BELT = 0.236
SPAWN = 8


def load(path):
    runs = {}
    for line in open(path):
        r = json.loads(line)
        runs.setdefault(r["case"], []).append(r)
    return runs


def ground(r):
    """(manifolds on the board's ground pair, points, warm points), over every ground pair."""
    pairs = [m for w, m in r["pairs"] if w == "ground"]
    manifolds = sum(len(m) for m in pairs)
    points = sum(p for m in pairs for p, _ in m)
    warm = sum(w for m in pairs for _, w in m)
    return manifolds, points, warm


def support(r):
    """Every pair of the board but the tank's: (manifolds, points, warm points)."""
    manifolds = sum(len(m) for _, m in r["pairs"])
    points = sum(p for _, m in r["pairs"] for p, _ in m)
    warm = sum(w for _, m in r["pairs"] for _, w in m)
    return manifolds, points, warm


def norm(v):
    return sum(x * x for x in v) ** 0.5


def flips(rs):
    """Sign changes of the board's vertical speed with at least 0.05 m/s on each side."""
    return sum(
        1
        for a, b in zip(rs, rs[1:])
        if a["v"][1] * b["v"][1] < 0 and abs(a["v"][1]) >= 0.05 and abs(b["v"][1]) >= 0.05
    )


def window(label, case, rs, name, settled):
    thick = rs[0]["thick"]
    vy = max(abs(r["v"][1]) for r in rs)
    speed = max(norm(r["v"]) for r in rs)
    end = max(norm(r["end"]) for r in rs)
    if settled:
        later = rs[SPAWN:]
        after = (
            f"{max(norm(r['v']) for r in later):.3f} | "
            f"{max(norm(r['end']) for r in later) / BELT:.2f} | {flips(later)}"
        )
    else:
        after = "- | - | -"
    sink = max(r["sink"] for r in rs)
    spring = [r["spring"] for r in rs]
    sup = [support(r) for r in rs]
    over4 = sum(1 for r in rs if ground(r)[0] > 4)
    points = sum(s[1] for s in sup)
    warm = sum(s[2] for s in sup)
    belt = max(abs(r["belt"]) for r in rs)
    return (
        f"| {label} | {case} | {name} | {speed:.3f} | {vy:.3f} | {end:.3f} ({end / BELT:.1f}) | "
        f"{flips(rs)} | {after} | {sink:.4f} ({sink / thick:.2f}) | {max(spring) / 1e3:.1f} | "
        f"{over4}/{len(rs)} | {warm}/{points} | {belt:.3f} |"
    )


HEAD = (
    "| Arm | Case | Window | Peak speed | Peak vy | Peak end speed (x belt) | vy flips | "
    f"Peak speed from tick {SPAWN} | Peak end speed from tick {SPAWN} (x belt) | vy flips from tick "
    f"{SPAWN} | Deepest sink (of thickness) | Peak law kN | Ticks >4 ground manifolds | "
    "Warm/points | Belt |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"
)


def summary(label, path):
    print(HEAD)
    for case, rs in sorted(load(path).items()):
        if case.startswith("phase3"):
            print(window(label, case, rs[0:64], "rest 0-63", True))
            print(window(label, case, rs[64:320], "pivot 64-319", False))
        else:
            print(window(label, case, rs, "parked 0-127", True))


def ticks(label, path, phase, lo, hi):
    for case, rs in sorted(load(path).items()):
        if case.split()[0] != f"phase{phase}":
            continue
        thick = rs[0]["thick"]
        print(f"== {label} {case}")
        print(
            " tick    vy  |end| (x belt) end_vy    sink (x thick) law kN run m/p  ground m/p/warm"
            "  other m/p/warm belt"
        )
        for r in rs[lo:hi]:
            g = ground(r)
            s = support(r)
            o = (s[0] - g[0], s[1] - g[1], s[2] - g[2])
            e = norm(r["end"])
            print(
                f'{r["t"]:5d} {r["v"][1]:+.3f} {e:6.3f} ({e / BELT:5.1f}) {r["end"][1]:+.3f} '
                f'{r["sink"]:.4f} ({r["sink"] / thick:4.2f}) {r["spring"] / 1e3:6.1f} '
                f'{r["run"][0]}/{r["run"][1]:<3d} {g[0]:2d}/{g[1]:2d}/{g[2]:2d}  '
                f'{o[0]:2d}/{o[1]:2d}/{o[2]:2d}  {r["belt"]:+.3f}'
            )


if sys.argv[1] == "summary":
    summary(sys.argv[2], sys.argv[3])
else:
    lo, hi = (int(sys.argv[5]), int(sys.argv[6]) + 1) if len(sys.argv) > 6 else (0, None)
    ticks(sys.argv[2], sys.argv[3], sys.argv[4], lo, hi)
