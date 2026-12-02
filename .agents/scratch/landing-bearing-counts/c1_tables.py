#!/usr/bin/env python3
"""Landing-bearing counts, C1 and the review's a-d (game state only): tables from the offline
`landing_bearing_c1` JSONL of each drive.

Usage: c1_tables.py OUT_DIR   (reads OUT_DIR/c1-<drive>.jsonl)

Every number printed is MEASURED on the named drive's records, replayed offline.
"""
import glob
import json
import os
import statistics
import sys
from collections import Counter, defaultdict

SHELLS = {"house_0004": (857, 0), "house_0025": (830, 0), "house_0072": (850, 5),
          "house_0005": ((668, 662), 20)}
SOIL = ["0.6 MPa/m", "4.68 MPa/m", "19 MPa/m"]


def load(path):
    with open(path) as f:
        return [json.loads(l) for l in f]


def median(xs):
    return statistics.median(xs) if xs else float("nan")


def main():
    out = sys.argv[1]
    drives = {os.path.basename(p)[3:-6]: load(p) for p in sorted(glob.glob(f"{out}/c1-*.jsonl"))}
    grounds = [g["ground"] for g in next(iter(drives.values()))[0]["grounds"]]

    print("## Checks of the reading (max over records)")
    print("| drive | records | start from previous | rewind COM mm (median, max) | rewind angle mrad (max) | clearance m | eff. mass rel | closing m/s (median, max) | unmatched penetration |")
    print("|---|---:|---:|---|---:|---:|---:|---|---:|")
    for name, rows in drives.items():
        prev = [r for r in rows if r["checks"]["source"] == "previous"]
        com = [r["checks"]["rewind_com_mm"] for r in prev]
        ang = [r["checks"]["rewind_angle_mrad"] for r in prev]
        clos = [r["checks"]["closing_m_s"] for r in rows]
        print(f"| {name} | {len(rows)} | {len(prev)} | {median(com):.2f}, {max(com, default=float('nan')):.2f} | "
              f"{max(ang, default=float('nan')):.2f} | {max(r['checks']['clearance_m'] for r in rows):.4f} | "
              f"{max(r['checks']['effective_mass_rel'] for r in rows):.3g} | {median(clos):.4f}, {max(clos):.4f} | "
              f"{sum(r['checks']['unmatched_penetration'] for r in rows)} |")

    print("\n## Go line 1: house_0025 alone against house_0025 in all-18, landings at the same tick from birth")
    if "0025-a" in drives and "all-18-b" in drives:
        def landings(rows):
            # The felled shell's own landings: per tick from its birth, the largest landing group
            # born at the shell's birth tick.
            mine = [r for r in rows if r["id"] == "house_0025" and r["taken"] == "Landing"]
            born = min(r["born"] for r in mine)
            out = {}
            for r in mine:
                if r["born"] == born and r["n"] > out.get(r["tick"] - born, {"n": 0})["n"]:
                    out[r["tick"] - born] = r
            return out
        a, b = landings(drives["0025-a"]), landings(drives["all-18-b"])
        common = sorted(set(a) & set(b))
        print("| tick from birth | today first a / b | today cascade a / b | "
              + " | ".join(f"{g}: same first set? (a / b)" for g in grounds) + " |")
        print("|---:|---|---|" + "---|" * len(grounds))
        for k in common:
            ra, rb = a[k], b[k]
            cells = []
            for i in range(len(grounds)):
                fa, fb = set(ra["grounds"][i]["first_joints"]), set(rb["grounds"][i]["first_joints"])
                ca = set(ra["grounds"][i]["cascade"]["joints"])
                cb = set(rb["grounds"][i]["cascade"]["joints"])
                cells.append(f"{'yes' if fa == fb else 'no'} ({len(fa)} / {len(fb)}; cascade "
                             f"{'same' if ca == cb else 'differs'} {len(ca)} / {len(cb)})")
            print(f"| {k} (n {ra['n']} / {rb['n']}) | {ra['today']['first']} / {rb['today']['first']} | "
                  f"{ra['today']['cascade']['cracked']} / {rb['today']['cascade']['cracked']} | "
                  + " | ".join(cells) + " |")
        print("only in one drive (tick from birth): a", sorted(set(a) - set(b)), "b", sorted(set(b) - set(a)))

    print("\n## Go line 2: resting shells, every joint whole, median first-pass count per ground")
    print("| drive | site | n | records | today | " + " | ".join(grounds) + " | per-chunk reading (4.68) | threshold |")
    print("|---|---|---:|---:|---:|" + "---:|" * len(grounds) + "---:|---:|")
    for name, rows in drives.items():
        by = defaultdict(list)
        for r in rows:
            if r["taken"] == "Resting" and r["id"] in SHELLS:
                by[(r["id"], r["n"])].append(r)
        for (site, n), rest in sorted(by.items()):
            uniform = SHELLS[site][1]
            cells = [median([r["grounds"][i]["first_whole"] for r in rest]) for i in range(len(grounds))]
            print(f"| {name} | {site} | {n} | {len(rest)} | {median([r['today']['first_whole'] for r in rest]):.0f} | "
                  + " | ".join(f"{c:.0f}" for c in cells)
                  + f" | {median([r['per_chunk_reading']['first_whole'] for r in rest]):.0f} | {max(25, 2 * uniform)} |")

    print("\n## Review b: the same resting shells as landed (cracked and opened as recorded), median first-pass count")
    print("| drive | site | n | records | today | " + " | ".join(grounds) + " |")
    print("|---|---|---:|---:|---:|" + "---:|" * len(grounds))
    for name, rows in drives.items():
        by = defaultdict(list)
        for r in rows:
            if r["taken"] == "Resting":
                by[(r["id"], r["n"])].append(r)
        for (site, n), rest in sorted(by.items()):
            cells = [median([r["grounds"][i]["first"] for r in rest]) for i in range(len(grounds))]
            print(f"| {name} | {site} | {n} | {len(rest)} | {median([r['today']['first'] for r in rest]):.0f} | "
                  + " | ".join(f"{c:.0f}" for c in cells) + " |")

    print("\n## Go line 3 and review c: house_0005's wall landings (groups of 150-250 chunks)")
    print("| drive | tick | n | closing record | today first | " + " | ".join(f"{g} first" for g in grounds)
          + " | today cascade (cracked, fragments) | " + " | ".join(f"{g} cascade" for g in grounds) + " |")
    print("|---|---:|---:|---|---:|" + "---:|" * len(grounds) + "---|" + "---|" * len(grounds))
    for name, rows in drives.items():
        for r in rows:
            if r["id"] != "house_0005" or r["taken"] != "Landing" or not (150 <= r["n"] <= 250):
                continue
            t = r["today"]
            casc = t.get("cascade", {})
            cells = [g["first"] for g in r["grounds"]]
            cas = [f"{g['cascade']['cracked']}, {g['cascade']['fragments']}" for g in r["grounds"]]
            print(f"| {name} | {r['tick']} | {r['n']} | {r['speed']:.2f} m/s | {t['first']} | "
                  + " | ".join(str(c) for c in cells)
                  + f" | {casc.get('cracked')}, {casc.get('fragments')} | " + " | ".join(cas) + " |")
    print("\nlanding face gaps of those landings, base ground: the terrain side's clearance histogram "
          "(all candidate chunks; engaged), bins <0, 0-1 cm, 1-2, 2-5, 5-10, 10-20, 20-40, >=40 cm")
    for name, rows in drives.items():
        for r in rows:
            if r["id"] != "house_0005" or r["taken"] != "Landing" or not (150 <= r["n"] <= 250):
                continue
            for s in r["grounds"][1]["seat"]["sides"]:
                if s.get("terrain") and "histogram" in s:
                    print(f"  {name} tick {r['tick']}: all {s['histogram'][0]}, engaged {s['histogram'][1]}, "
                          f"peak {s['peak_pa'] / 1e3:.0f} kPa, deepest engaged gap {1e3 * s['deepest_engaged_gap_m']:.1f} mm")

    print("\n## Review a: resting records' centre of pressure against the candidates' outline (base ground, every side)")
    print("| drive | sides | Inside | Edge | Outside | uncarried other | point/line/plane | records with >1 side |")
    print("|---|---:|---:|---:|---:|---:|---|---:|")
    for name, rows in drives.items():
        where, ranges, multi, other = Counter(), Counter(), 0, 0
        n = 0
        for r in rows:
            if r["taken"] != "Resting":
                continue
            sides = r["grounds"][1]["seat"]["sides"]
            multi += len(sides) > 1
            for s in sides:
                n += 1
                where[s.get("where")] += 1
                ranges[s.get("range")] += 1
                if "uncarried" in s and s.get("where") != "Outside":
                    other += 1
        print(f"| {name} | {n} | {where['Inside']} | {where['Edge']} | {where['Outside']} | {other} | "
              f"{ranges['Point']}/{ranges['Line']}/{ranges['Plane']} | {multi} |")

    print("\n## Review d: the supported owner's law per record (failures per tick)")
    print("| drive | taken | ground | records | records failing any | failures (median, max) | by cause (all records) | spin-only failures (total) |")
    print("|---|---|---|---:|---:|---|---|---:|")
    for name, rows in drives.items():
        for taken in ["Resting", "Mixed"]:
            for gi in [1, len(grounds) - 1]:
                sel = [r for r in rows if r["taken"] == taken and "supported" in r["grounds"][gi]]
                if not sel:
                    continue
                counts = [sum(r["grounds"][gi]["supported"]["spin"].values()) for r in sel]
                causes = Counter()
                for r in sel:
                    causes.update(r["grounds"][gi]["supported"]["spin"])
                only = sum(r["grounds"][gi]["supported"]["spin_only"] for r in sel)
                print(f"| {name} | {taken} | {grounds[gi]} | {len(sel)} | {sum(c > 0 for c in counts)} | "
                      f"{median(counts):.0f}, {max(counts)} | {dict(causes)} | {only} |")

    print("\n## Seat outcomes (every record, every ground): sides solved, uncarried, Newton steps, residual")
    for name, rows in drives.items():
        solved = uncarried = 0
        newton, residual = [], []
        for r in rows:
            for g in r["grounds"]:
                for s in g["seat"]["sides"]:
                    if "uncarried" in s:
                        uncarried += 1
                    else:
                        solved += 1
                        newton.append(s["newton"])
                        residual.append(s["residual"])
        print(f"  {name}: solved {solved}, uncarried {uncarried}, newton median {median(newton)} max {max(newton, default=0)}, "
              f"residual max {max(residual, default=0):.2e}")


if __name__ == "__main__":
    main()
