#!/usr/bin/env python3
"""Landing-bearing counts, play causes (game state only): where the joints that crack or open in
the junction-and-house rubble drive come from. Reads one drive's server log (the TEMPORARY
`rest_diag` lines) and, if given, the offline replay's JSONL (`landing_bearing_play`).

Usage: play_causes.py SERVER_LOG [REPLAY_JSONL]

Every number it prints is MEASURED on that drive, except the drop heights, DERIVED as v^2 / 2g.
"""
import json
import math
import sys
from collections import Counter, defaultdict

G = 9.81  # m/s^2, the drop-height derivation only
TICK_HZ = 32.0


def lines(path):
    with open(path, errors="replace") as f:
        for raw in f:
            at = raw.find("rest_diag {")
            if at < 0:
                continue
            try:
                yield json.loads(raw[at + len("rest_diag "):])
            except json.JSONDecodeError:
                continue


def band(value, edges, labels):
    for edge, label in zip(edges, labels):
        if value < edge:
            return label
    return labels[-1]


def main():
    log = sys.argv[1]
    replay = sys.argv[2] if len(sys.argv) > 2 else None
    tanks = {}
    landsum = {}
    ground = defaultdict(list)  # c -> [(x, z, ground y)]
    events = []  # (tick, c, joint, cause, xyz, extra)
    births = []  # (tick, cause, sizes, construction)
    pieces = []
    ids = {}
    landings = []  # landcause lines
    opened = defaultdict(set)  # (e, tick) -> joints a crumble separated
    for line in lines(log):
        k = line.get("k")
        t = line.get("tick")
        if k == "tanks":
            tanks[t] = line
        elif k == "landsum":
            landsum[(line["e"], t)] = line
        elif k == "crumbled":
            opened[(line["e"], t)].update(line["separated"])
        elif k == "site":
            ids[line["c"]] = line["id"]
            for row in line["chunks"]:
                if len(row) >= 7:
                    ground[line["c"]].append((row[4], row[6], row[5] - row[1]))
        elif k == "buried":
            ids[line["c"]] = line["id"]
        elif k == "cut":
            for j, x, y, z in line["separated"]:
                events.append((t, line["c"], j, "breach cut (tank contact, bounded)", (x, y, z),
                               {"opened": True}))
            births.append((t, "breach cut (tank contact, bounded)", line["sizes"], line["c"]))
        elif k == "law":
            who = "moving owner's law" if line["moving"] else "placed owner's law"
            spin = math.sqrt(sum(s * s for s in line.get("spin", [0, 0, 0])))
            for f in line.get("fail", []):
                xyz = f[6] if len(f) > 6 else None
                events.append((t, line["c"], f[0], f"{who}: {f[1]}", xyz,
                               {"spin": spin, "opened": bool(f[5])}))
            for p in line.get("push", []):
                xyz = p[6] if len(p) > 6 else None
                events.append((t, line["c"], p[0], f"{who}: push rule (source load)", xyz, {}))
            if line.get("departures"):
                births.append((t, f"{who}: release", [d["n"] for d in line["departures"]], line["c"]))
            if line.get("split"):
                births.append((t, f"{who}: split", line["split"], line["c"]))
        elif k == "landcause":
            landings.append(line)
        elif k == "pieces":
            pieces.append(line)
    # Each landing's construction, kind and closing from its summary of the same tick.
    land_kind_names = {0: "on a moving piece", 1: "on placed matter", 2: "on placed matter",
                       3: "on the ground", 4: "on a tank or other body"}
    landing_rows = []
    for line in landings:
        s = landsum.get((line["e"], line["tick"]))
        if s is None:
            continue
        patches = s["patches"]
        struck = sum(p[2] for p in patches)
        closing = sum(p[2] * p[3] for p in patches) / struck if struck > 0 else 0.0
        kinds = Counter()
        for p in patches:
            kinds[p[1]] += p[2]
        main_kind = kinds.most_common(1)[0][0] if kinds else 3
        where = land_kind_names.get(main_kind, "?")
        blow_at = [sum(p[2] * p[4 + i] for p in patches) / struck for i in range(3)] if struck else None
        cause = f"landing law ({where})"
        row = {"tick": line["tick"], "c": s["c"], "n": s["n"], "closing": closing,
               "collision": 0.5 * struck * closing, "share": line["energy"], "cracks": len(line["causes"]),
               "where": where, "sizes": line.get("sizes", [])}
        landing_rows.append(row)
        for j, kind, _pass, _paid, x, y, z in (c[:7] for c in line["causes"]):
            d = math.dist((x, y, z), blow_at) if blow_at else None
            events.append((line["tick"], s["c"], j, f"{cause}: {kind}", (x, y, z),
                           {"closing": closing, "from_blow": d,
                            "opened": j in opened[(line["e"], line["tick"])]}))
        if len(line.get("sizes", [])) > 1:
            births.append((line["tick"], cause, line["sizes"], s["c"]))
    contact_ticks = sorted(t for t, l in tanks.items() if l["contacts"])
    first = contact_ticks[0] if contact_ticks else min(tanks) if tanks else 0
    end = max(tanks) if tanks else first

    def ground_at(c, x, z):
        pts = ground.get(c)
        if not pts:
            return None
        best = min(pts, key=lambda p: (p[0] - x) ** 2 + (p[1] - z) ** 2)
        return best[2]

    def tank_distance(t, xyz):
        line = tanks.get(t)
        if line is None or xyz is None:
            return None, None
        if line["contacts"]:
            return min(math.dist(xyz, c) for c in line["contacts"]), "contact"
        return min(math.dist(xyz, a) for a in line["at"]), "hull"

    print(f"# {log}")
    print(f"first tank contact tick {first}, last tick {end}, ticks with a tank contact {len(contact_ticks)}")

    # 0. The tanks' passes: each tank's distance from where it stood 120 ticks (3.75 s) before the
    # first contact, at rest before its run-up; a pass ends where that distance stops growing (out)
    # or shrinking (back) by more than 0.5 m. A line whose tank jumped more than 5 m in one tick
    # (the spawn's placeholder pose) is skipped. Each contact goes to the nearest tank.
    order = [t for t in sorted(tanks) if t >= first - 120]
    starts = tanks[order[0]]["at"]
    reach = {i: [] for i in range(len(starts))}
    last = starts
    for t in order:
        at_t = tanks[t]["at"][:len(starts)]
        if any(math.dist(a, b) > 5.0 for a, b in zip(at_t, last)):
            continue
        last = at_t
        for i, at in enumerate(at_t):
            reach[i].append((t, math.dist(at, starts[i])))
    passes = {}
    for i, series in reach.items():
        turns, out, extreme = [], True, series[0][1]
        for t, d in series:
            if out and d > extreme:
                extreme = d
            elif out and d < extreme - 0.5:
                turns.append(t)
                out, extreme = False, d
            elif not out and d < extreme:
                extreme = d
            elif not out and d > extreme + 0.5:
                turns.append(t)
                out, extreme = True, d
        passes[i] = turns

    def pass_of(t, xyz):
        at = tanks[t]["at"] if t in tanks else starts
        i = min(range(len(starts)), key=lambda k: math.dist(xyz, at[k]))
        return i, sum(1 for turn in passes[i] if turn <= t)

    print("\n## 0. The tanks' passes (a pass ends where the tank turns back)")
    contact_pass = Counter()
    for t in contact_ticks:
        for c in tanks[t]["contacts"]:
            contact_pass[pass_of(t, c)] += 1
    for i in passes:
        own = {p: n for (k, p), n in contact_pass.items() if k == i}
        print(f"tank {i}: turns at ticks {passes[i][:8]}{' ...' if len(passes[i]) > 8 else ''}; "
              f"contact points by pass (0 is the first run in): {dict(sorted(own.items()))}")
    # 1. Joints by cause: every event, and each joint's first event.
    seen = {}
    for e in sorted(events, key=lambda e: e[0]):
        if e[0] < first:
            continue
        seen.setdefault((e[1], e[2]), e)
    by_cause = Counter(e[3] for e in seen.values())
    all_events = Counter(e[3] for e in events if e[0] >= first)
    openings = Counter(e[3] for e in events if e[0] >= first and e[5].get("opened"))
    print("\n## 1. Joints by cause (first event of each joint; every event)")
    print("| cause | joints (first event) | events | openings | median distance to tank (m), contact/hull | median height (m) |")
    print("|---|---:|---:|---:|---|---:|")
    for cause, n in by_cause.most_common():
        ds, kinds_d, hs = [], Counter(), []
        for e in seen.values():
            if e[3] != cause:
                continue
            d, how = tank_distance(e[0], e[4])
            if d is not None:
                ds.append(d)
                kinds_d[how] += 1
            if e[4] is not None:
                g = ground_at(e[1], e[4][0], e[4][2])
                if g is not None:
                    hs.append(e[4][1] - g)
        med = sorted(ds)[len(ds) // 2] if ds else float("nan")
        mh = sorted(hs)[len(hs) // 2] if hs else float("nan")
        print(f"| {cause} | {n} | {all_events[cause]} | {openings[cause]} | {med:.2f} ({kinds_d['contact']}/{kinds_d['hull']}) | {mh:.2f} |")
    for cause in sorted(set(all_events) - set(by_cause)):
        print(f"| {cause} | 0 | {all_events[cause]} | {openings[cause]} | | |")
    print(f"| total | {sum(by_cause.values())} | {sum(all_events.values())} | {sum(openings.values())} | | |")
    print("\n### by cause over time (first events per 5 s from the first tank contact)")
    steps = defaultdict(Counter)
    for e in seen.values():
        steps[int((e[0] - first) / (5 * TICK_HZ))][e[3]] += 1
    causes = [c for c, _ in by_cause.most_common()]
    print("| s | " + " | ".join(causes) + " |")
    print("|---|" + "---:|" * len(causes))
    for s in sorted(steps):
        print(f"| {5 * s}-{5 * s + 5} | " + " | ".join(str(steps[s][c]) for c in causes) + " |")
    # Distance and height bands per cause.
    print("\n### distance from the nearest tank contact (hull where none that tick), joints per band")
    edges, labels = [1, 2, 4, 8, math.inf], ["<1 m", "1-2", "2-4", "4-8", ">=8"]
    print("| cause | " + " | ".join(labels) + " |")
    print("|---|" + "---:|" * len(labels))
    for cause in causes:
        row = Counter()
        for e in seen.values():
            if e[3] == cause:
                d, _ = tank_distance(e[0], e[4])
                if d is not None:
                    row[band(d, edges, labels)] += 1
        print(f"| {cause} | " + " | ".join(str(row[l]) for l in labels) + " |")
    # 2. Piece sizes at 5 s steps.
    def path(cause):
        if cause.startswith("breach cut") or cause.startswith("placed owner's law"):
            return "1 standing building at the ram contact"
        if cause.startswith("landing law (on a tank"):
            return "3 tank driving on through loose pieces"
        return "2 loose groups falling and landing"

    print("\n### by the ram's path (events from the first tank contact; pass 0 is the first run in)")
    print("| path | joints (first event) | events | openings | events in pass 0 | single-chunk pieces made | median distance to tank (m) |")
    print("|---|---:|---:|---:|---:|---:|---:|")
    groups_ = sorted({path(e[3]) for e in events})
    made_singles = Counter()
    for _t, cause, sizes, _c in births:
        made_singles[path(cause)] += sum(1 for s in sizes if s == 1)
    for g in groups_:
        evs = [e for e in events if e[0] >= first and path(e[3]) == g]
        firsts = [e for e in seen.values() if path(e[3]) == g]
        ds = sorted(d for d, _ in (tank_distance(e[0], e[4]) for e in firsts) if d is not None)
        p0 = sum(1 for e in evs if e[4] is not None and pass_of(e[0], e[4])[1] == 0)
        print(f"| {g} | {len(firsts)} | {len(evs)} | {sum(1 for e in evs if e[5].get('opened'))} | {p0} | "
              f"{made_singles[g]} | {ds[len(ds) // 2] if ds else float('nan'):.2f} |")
    print("\n### by construction and the ram's path, with the causes inside each path (joints, first event)")
    print("| construction | path | joints (first event) | openings | single-chunk pieces made | "
          "distance to tank m: median; <1 / 1-2 / 2-4 / >=4 | causes |")
    print("|---|---|---:|---:|---:|---|---|")
    singles_c = Counter()
    for _t, cause, sizes, c in births:
        singles_c[(c, path(cause))] += sum(1 for s in sizes if s == 1)
    for c in sorted({e[1] for e in seen.values()}):
        for g in groups_:
            firsts = [e for e in seen.values() if e[1] == c and path(e[3]) == g]
            evs = [e for e in events if e[0] >= first and e[1] == c and path(e[3]) == g]
            inner = Counter(e[3] for e in firsts)
            ds = sorted(d for d, _ in (tank_distance(e[0], e[4]) for e in firsts) if d is not None)
            bands = Counter(band(d, [1, 2, 4, math.inf], ["<1", "1-2", "2-4", ">=4"]) for d in ds)
            dist = (f"{ds[len(ds) // 2]:.2f}; " if ds else "; ") + " / ".join(
                str(bands[b]) for b in ["<1", "1-2", "2-4", ">=4"])
            print(f"| {ids.get(c, c)} | {g} | {len(firsts)} | {sum(1 for e in evs if e[5].get('opened'))} | "
                  f"{singles_c[(c, g)]} | {dist} | {', '.join(f'{k} {n}' for k, n in inner.most_common())} |")

    print("\n## 2. Piece sizes (moving pieces, chunks per piece) at 5 s steps")
    edges2, labels2 = [2, 5, 10, 50, math.inf], ["1", "2-4", "5-9", "10-49", ">=50"]
    print("| tick | s from first contact | pieces | " + " | ".join(labels2) + " | chunks in pieces |")
    print("|---:|---:|---:|" + "---:|" * len(labels2) + "---:|")
    for line in pieces:
        if line["tick"] < first - 5 * TICK_HZ:
            continue
        sizes = [p[1] for p in line["pieces"]]
        row = Counter(band(s, edges2, labels2) for s in sizes)
        print(f"| {line['tick']} | {(line['tick'] - first) / TICK_HZ:.0f} | {len(sizes)} | "
              + " | ".join(str(row[l]) for l in labels2) + f" | {sum(sizes)} |")
    print("\n### pieces born, and single-chunk pieces, by the event that made them")
    made = Counter()
    singles = Counter()
    for _t, cause, sizes, _c in births:
        made[cause] += len(sizes)
        singles[cause] += sum(1 for s in sizes if s == 1)
    print("| cause | pieces made | single-chunk |")
    print("|---|---:|---:|")
    for cause, n in made.most_common():
        print(f"| {cause} | {n} | {singles[cause]} |")
    # 3. Landings that crack.
    print("\n## 3. Landings that crack: closing speed (DERIVED drop height v^2/2g)")
    cedges = [0.3, 1.0, 3.0, 6.0, math.inf]
    clabels = ["<0.3 m/s (<5 mm)", "0.3-1 (5 mm-5 cm)", "1-3 (5-46 cm)", "3-6 (0.46-1.8 m)",
               ">=6 (>1.8 m)"]
    rows = defaultdict(lambda: [0, 0, 0.0, 0])
    for r in landing_rows:
        if r["cracks"] == 0:
            continue
        key = (r["where"], band(r["closing"], cedges, clabels))
        rows[key][0] += 1
        rows[key][1] += r["cracks"]
        rows[key][2] += r["share"]
        rows[key][3] += sum(1 for s in r["sizes"] if s == 1) if len(r["sizes"]) > 1 else 0
    total_cracks = sum(v[1] for v in rows.values())
    print("| landing on | closing | landings | cracks or opens | share of landing cracks | single-chunk pieces made | energy share (J) |")
    print("|---|---|---:|---:|---:|---:|---:|")
    for key in sorted(rows):
        v = rows[key]
        print(f"| {key[0]} | {key[1]} | {v[0]} | {v[1]} | {v[1] / max(total_cracks, 1):.1%} | {v[3]} | {v[2]:.1f} |")
    far = Counter()
    for e in events:
        if e[3].startswith("landing law") and e[5].get("from_blow") is not None:
            far[band(e[5]["from_blow"], [0.5, 1, 2, 4, math.inf], ["<0.5", "0.5-1", "1-2", "2-4", ">=4"])] += 1
    sizes = defaultdict(lambda: [0, 0, 0])
    for r in landing_rows:
        key = "2-9 chunks" if r["n"] < 10 else "10+ chunks"
        sizes[key][0] += r["cracks"] > 0
        sizes[key][1] += r["cracks"]
        sizes[key][2] += sum(1 for s in r["sizes"] if s == 1) if len(r["sizes"]) > 1 else 0
    print("\nlandings that crack by the landed group's size: "
          + "; ".join(f"{k}: {v[0]} landings, {v[1]} cracks, {v[2]} single-chunk pieces made"
                      for k, v in sorted(sizes.items())))
    print("\nlanding cracks by distance from their landing's struck point (m): "
          + ", ".join(f"{k}: {far[k]}" for k in ["<0.5", "0.5-1", "1-2", "2-4", ">=4"]))
    # 4. The offline replays.
    if replay:
        print("\n## 4. One-tick counterfactuals (offline replay)")
        land = Counter()
        laws = Counter()
        table = defaultdict(Counter)
        for raw in open(replay):
            r = json.loads(raw)
            if r["k"] == "landing":
                t = table[band(r["closing_m_s"], cedges, clabels)]
                t["landings"] += 1
                for field in ["cracked", "separated", "singles"]:
                    t[f"today {field}"] += r["today"][field]
                    t[f"bed {field}"] += r["bed"]["4.68 MPa/m"][field]
                    t[f"rigid {field}"] += r["bed"]["touching only"][field]
                t["bed uncarried"] += r["bed"]["4.68 MPa/m"]["uncarried"]
                land["landings"] += 1
                land["today"] += r["today"]["cracked"]
                land["today singles"] += r["today"]["singles"]
                for name, b in r["bed"].items():
                    land[f"bed {name} singles"] += b["singles"]
                land["recorded"] += r["recorded"] or 0
                for name, b in r["bed"].items():
                    land[f"bed {name}"] += b["cracked"]
                    land[f"bed {name} uncarried"] += b["uncarried"]
                if r["closing_m_s"] < 0.3:
                    land["slow landings"] += 1
                    land["slow today"] += r["today"]["cracked"]
                    for name, b in r["bed"].items():
                        land[f"slow bed {name}"] += b["cracked"]
            elif r["k"] == "law":
                laws["runs"] += 1
                laws["failed"] += r["failed"]
                if "as_ran" not in r:
                    laws["no state"] += r["failed"]
                    continue
                laws["state matches"] += int(r["state_matches_pre"])
                laws["as ran kept"] += r["as_ran"][1]
                laws["zero spin kept"] += r["zero_spin"][1]
                if r["in_contact"]:
                    laws["in contact failed"] += r["failed"]
                    laws["supported kept"] += r["supported"][1]
                    laws["supported zero spin kept"] += r["supported_zero_spin"][1]
                    laws["supported new"] += r["supported"][0] - r["supported"][1]
                else:
                    laws["free flight failed"] += r["failed"]
        cols = ["landings", "today cracked", "bed cracked", "rigid cracked", "today separated",
                "bed separated", "today singles", "bed singles", "bed uncarried"]
        print("| closing | " + " | ".join(cols) + " |")
        print("|---|" + "---:|" * len(cols))
        for key in clabels:
            if key in table:
                print(f"| {key} | " + " | ".join(str(table[key][c]) for c in cols) + " |")
        total = sum(table.values(), Counter())
        print("| total | " + " | ".join(str(total[c]) for c in cols) + " |")
        print("landings:", dict(land))
        print("moving owner's law runs:", dict(laws))


if __name__ == "__main__":
    main()
