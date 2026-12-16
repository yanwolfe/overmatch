"""The stop-press shadow's lines read for the report (the game's track physics on loose building
pieces, game state only).

Reads the probe's stdout (`SHADOW`, `SHADOW-FREE`, `PARK-SETUP`, `CHUNK-SETUP` lines) from one or
more files. Usage: python3 shadow_table.py <out> [<out> ...]

Verdicts per piece, in the probe's order: (i-first) the balance's first solve, (i) the pick's loop,
(ii) the solver's normal press, (iii) its whole press, (o) no press with the tanks no rest, (i') the
pick's loop with the support law on ground only; `H` held, `-` not judged, else the gate that freed
it. Every count is over piece-steps of pieces (a) holds unless named otherwise. "Still" is the
hull's fastest point under 0.05 m/s (`tip`, the re-derived rest line); "centre" is the centre's
speed under 0.05 m/s (the lane's line as written).
"""

import json
import statistics
import sys
from collections import Counter, defaultdict

REST = 0.05  # m/s, the lane's rest line.
ROLES = ["stop", "side plate", "hull proxy"]
FIRST, PICK, NORMAL, WHOLE, NONE, OWN = range(6)
# `press` order: (i-first), (i), (ii), (iii), (i').
P_FIRST, P_PICK, P_NORMAL, P_WHOLE, P_OWN = range(5)

shadow, frees, names = defaultdict(list), defaultdict(list), {}
for path in sys.argv[1:]:
    for line in open(path):
        tag, _, body = line.partition(" ")
        if tag == "SHADOW":
            r = json.loads(body)
            shadow[r["case"]].append(r)
        elif tag == "SHADOW-FREE":
            r = json.loads(body)
            frees[r["case"]].append(r)
        elif tag == "PARK-SETUP":
            r = json.loads(body)
            names[r["case"]] = {i: n for n, i in r["ids"]}
        elif tag == "CHUNK-SETUP":
            r = json.loads(body)
            names[r["case"]] = {r["id"]: "chunk"}


def held(v):
    return v == "H"


def order(case):
    return (0 if case.startswith("pivot") else 1 if case.startswith("straight") else 2, case)


cases = sorted(shadow, key=order)
heaps = [c for c in cases if c.startswith(("pivot", "straight"))]


def steps(case):
    return [r for r in sorted(shadow[case], key=lambda r: r["t"]) if not r.get("none")]


def pieces(r):
    """Each listed piece: id, (a) holds it, verdicts, presses (N), roles, pressed, local place."""
    for p in r["pieces"]:
        yield dict(zip(["id", "a", "v", "press", "roles", "pressed", "local"], p))


def fmt(c):
    return ", ".join(f"{k} {n}" for k, n in sorted(c.items())) or "none"


def m1(rows, k, verdict):
    """(a)-held piece-steps the loop `k` (0: (i), 1: (i')) pressed in any pass; of them freed."""
    c = Counter()
    for r in rows:
        for p in pieces(r):
            if p["a"] and p["pressed"][k]:
                c["pressed"] += 1
                c["freed"] += not held(p["v"][verdict])
    return c


def share(c):
    return f"{100 * c['freed'] / c['pressed']:.1f} %" if c["pressed"] else "-"


print("## The free share at the tank's press (M1), and who is pressed\n")
print("| run | steps; still (tip); still (centre) | (i): (a)-held piece-steps the balance presses;"
      " freed; share | (i'): pressed; freed; share | (i-first): pressed; freed |"
      " (i): (a)-held not pressed, freed (the chain) | (ii): solver-pressed; freed under (ii);"
      " under (iii) | (o): freed with no press | free pieces the solver's rigid rows press |"
      " unsettled solves; unmatched points |")
print("|---|---|---|---|---|---|---|---|---|---|")
for case in cases:
    rows = steps(case)
    c = Counter()
    for r in rows:
        c["steps"] += 1
        c["still"] += r["tip"] < REST
        c["centre"] += r["v"] < REST
        c["unsettled"] += r["unsettled"]
        for t in r["tanks"]:
            c["unmatched"] += t["unmatched"]
            c["free_pressed"] += t["free_pressed"]
        for p in pieces(r):
            if not p["a"]:
                continue
            if not p["pressed"][0] and not held(p["v"][PICK]):
                c["chain"] += 1
            if p["press"][P_FIRST] > 0:
                c["first"] += 1
                c["first_freed"] += not held(p["v"][FIRST])
            if p["press"][P_NORMAL] > 0:
                c["solver"] += 1
                c["ii_freed"] += not held(p["v"][NORMAL])
                c["iii_freed"] += not held(p["v"][WHOLE])
            c["none_freed"] += not held(p["v"][NONE])
    i, own = m1(rows, 0, PICK), m1(rows, 1, OWN)
    print(f"| {case} | {c['steps']}; {c['still']}; {c['centre']} | {i['pressed']}; {i['freed']};"
          f" {share(i)} | {own['pressed']}; {own['freed']}; {share(own)} |"
          f" {c['first']}; {c['first_freed']} | {c['chain']} |"
          f" {c['solver']}; {c['ii_freed']}; {c['iii_freed']} | {c['none_freed']} |"
          f" {c['free_pressed']} | {c['unsettled']}; {c['unmatched']} |")
for label, group in [("Heap runs together", heaps), ("All runs together", cases)]:
    rows = [r for case in group for r in steps(case)]
    i, own = m1(rows, 0, PICK), m1(rows, 1, OWN)
    print(f"\n{label}: (i) {i['freed']} of {i['pressed']}, {share(i)};"
          f" (i') {own['freed']} of {own['pressed']}, {share(own)}.")

print("\n## Verdicts that disagree (R2), over pieces (a) holds: still (tip); still (centre); all steps\n")
print("| run | (i-first) vs (ii) | (i) vs (ii) | (i') vs (ii) | (ii) vs (iii) | (a) vs (i) | (a) vs (i') |")
print("|---|---|---|---|---|---|---|")
PAIRS = [(FIRST, NORMAL), (PICK, NORMAL), (OWN, NORMAL), (NORMAL, WHOLE), (None, PICK), (None, OWN)]
for case in cases:
    c = Counter()
    for r in steps(case):
        still, centre = r["tip"] < REST, r["v"] < REST
        for p in pieces(r):
            if not p["a"]:
                continue
            v = [held(x) for x in p["v"]]
            for k, (a, b) in enumerate(PAIRS):
                d = (True if a is None else v[a]) != v[b]
                c[k] += d
                c[(k, "s")] += d and still
                c[(k, "c")] += d and centre
    print(f"| {case} | " + " | ".join(f"{c[(k, 's')]}; {c[(k, 'c')]}; {c[k]}" for k in range(len(PAIRS)))
          + " |")

print("\n## The balance's press beside the solver's (kN; medians over the steps named)\n")
print("| run | steps read | on fixed: balance; solver normal | on held: balance (i); (i'); solver normal |"
      " total: balance; solver normal; largest gap | run faces, solver | support law vertical: all;"
      " through free pieces | support applied at Settle, vertical | hull velocity after: predicted"
      " minus actual (m/s) |")
print("|---|---|---|---|---|---|---|---|---|")
for case in cases:
    rows = steps(case)
    parked = [r for r in rows if r["phase"] == "parked"]
    pick = parked if parked else [r for r in rows if r["tip"] < REST]
    label = "parked" if parked else "still"
    pairs = [(r, r["tanks"][0]) for r in pick if r["tanks"]]
    if not pairs:
        continue
    med = lambda f: statistics.median(f(r, t) for r, t in pairs) / 1e3
    gap = max(abs(sum(t["balance"]) - t["solver"][0] - t["solver"][1]) for _, t in pairs) / 1e3
    dv = statistics.median(
        sum((a - b) ** 2 for a, b in zip(t["predicted"][0], r["after"][0])) ** 0.5 for r, t in pairs)
    print(f"| {case} | {label} {len(pairs)} | {med(lambda r, t: t['balance'][0]):.1f};"
          f" {med(lambda r, t: t['solver'][0]):.1f} | {med(lambda r, t: t['balance'][1]):.1f};"
          f" {med(lambda r, t: t['balance_own'][1]):.1f}; {med(lambda r, t: t['solver'][1]):.1f} |"
          f" {med(lambda r, t: sum(t['balance'])):.1f}; {med(lambda r, t: t['solver'][0] + t['solver'][1]):.1f};"
          f" {gap:.1f} | {med(lambda r, t: t['run_face']):.1f} | {med(lambda r, t: t['support'][1]):.1f};"
          f" {med(lambda r, t: t['support_free'][1]):.1f} | {med(lambda r, t: r['grip'][1]):.1f} |"
          f" {dv:.4f} |")

print("\n## Where (i) and (i') free what (a) holds, pressed (piece-steps)\n")
print("| run | shadow | by the collider pressing it | by phase | front; rear half | by gate |"
      " chain frees (not pressed), by phase |")
print("|---|---|---|---|---|---|---|")
for case in cases:
    for name, k, verdict in [("(i)", 0, PICK), ("(i')", 1, OWN)]:
        by_role, by_phase, by_gate, chain, ends = Counter(), Counter(), Counter(), Counter(), Counter()
        for r in steps(case):
            for p in pieces(r):
                if not p["a"] or held(p["v"][verdict]):
                    continue
                if p["pressed"][k]:
                    roles = [ROLES[i] for i in range(3) if p["roles"] >> i & 1] or ["(a later pass)"]
                    by_role.update(roles)
                    by_phase[r["phase"]] += 1
                    by_gate[p["v"][verdict]] += 1
                    if p["local"]:
                        ends["front" if p["local"][2] < 0 else "rear"] += 1
                else:
                    chain[r["phase"]] += 1
        if by_phase or chain:
            print(f"| {case} | {name} | {fmt(by_role)} | {fmt(by_phase)} | {ends['front']}; {ends['rear']} |"
                  f" {fmt(by_gate)} | {fmt(chain)} |")

print("\n## (a)'s frees of a piece held the step before, with the hull still (the wrench's parts)\n")
print("| run | frees still: count; by gate | the part that moved most, by count |"
      " median change: stations; momentum; passed (N) |")
print("|---|---|---|---|")
for case in cases:
    events = [e for e in frees.get(case, []) if e["tip"] < REST]
    gates = Counter(e["gate"] or "not judged" for e in events)
    moved, changes = Counter(), defaultdict(list)
    for e in events:
        if not e["was"] or not e["now"]:
            moved["no reading"] += 1
            continue
        delta = {}
        for name, i in [("stations", 0), ("momentum", 3), ("passed", 5)]:
            a, b = e["was"][i], e["now"][i]
            delta[name] = sum((x - y) ** 2 for x, y in zip(a, b)) ** 0.5
            changes[name].append(delta[name])
        moved[max(delta, key=delta.get)] += 1
    med = lambda k: f"{statistics.median(changes[k]):.0f}" if changes[k] else "-"
    print(f"| {case} | {len(events)}; {fmt(gates)} | {fmt(moved)} |"
          f" {med('stations')}; {med('momentum')}; {med('passed')} |")

print("\n## #446: held piece-steps whose rest on a moving support asks past its μN\n")
print("| run | held piece-steps | with a rest on a moving support that slides |"
      " ask past μN; on a body (the hull) | largest ask / μN | largest slide (m/s) |")
print("|---|---|---|---|---|---|")
all446 = Counter()
for case in cases:
    c, worst, slide = Counter(), 0.0, 0.0
    for r in steps(case):
        c["held"] += r["held"]
        for _, ask, mu_n, s, on_body in r["slips"]:
            c["slides"] += 1
            past = ask > mu_n
            c["past"] += past
            c["body"] += past and on_body
            worst = max(worst, ask / mu_n if mu_n > 0 else float("inf"))
            slide = max(slide, s)
    all446.update(c)
    print(f"| {case} | {c['held']} | {c['slides']} | {c['past']}; {c['body']} | {worst:.2f} |"
          f" {slide:.3f} |")
print(f"\nAll runs: {all446['past']} of {all446['held']} held piece-steps ask past μN"
      f" ({all446['body']} on the hull).")

print("\n## The named pieces (fixtures 1 and 2): verdict steps, held / judged, by shadow\n")
print("| run | piece | phase | (a) | (i-first) | (i) | (ii) | (iii) | (i') |"
      " mean press (i); (ii); (iii); (i') (kN) | (i) changes step to step |")
print("|---|---|---|---|---|---|---|---|---|---|---|")
SHOWN = [FIRST, PICK, NORMAL, WHOLE, OWN]
PRESS = [P_PICK, P_NORMAL, P_WHOLE, P_OWN]
for case in cases:
    if case not in names:
        continue
    for phase in ["lower", "drive", "parked"]:
        rows = [r for r in steps(case) if r["phase"] == phase]
        if not rows:
            continue
        for pid, name in names[case].items():
            c, press, last, flips = Counter(), defaultdict(list), None, 0
            for r in rows:
                p = next((p for p in pieces(r) if p["id"] == pid), None)
                v, pr, a = (["-"] * 6, [0.0] * 5, False) if p is None else (p["v"], p["press"], p["a"])
                c["steps"] += 1
                c["a"] += bool(a)
                for i in SHOWN:
                    c[i] += held(v[i])
                    c[f"j{i}"] += v[i] != "-"
                for i in PRESS:
                    press[i].append(pr[i])
                now = held(v[PICK])
                flips += last is not None and now != last
                last = now
            cells = " | ".join(f"{c[i]}/{c[f'j{i}']}" for i in SHOWN)
            means = "; ".join(f"{statistics.mean(press[i]) / 1e3:.1f}" for i in PRESS)
            print(f"| {case} | {name} | {phase} {c['steps']} | {c['a']} | {cells} | {means} | {flips} |")
