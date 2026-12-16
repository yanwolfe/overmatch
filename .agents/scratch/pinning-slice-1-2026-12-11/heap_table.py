"""Fixture 3's table (the game's track physics on loose building pieces, game state only).

Reads the heap probe's stdout (`HEAP` lines). Usage: python3 heap_table.py <out>

Per run: steps; the fastest piece over the run and the steps it passes the hull's speed plus the
1.25 m/s overlap speed (DESIGN section 7), with the verdicts and tank colliders of the pieces that
pass; the hull's highest rise over its start (the fixed heap's was 0.94 m, MEASURED by BUILD-B);
piece-steps freed under a footprint; awake pieces and the tank's sleep at the end; and the pin's
stage time per step, wall and CPU (mean, 99th percentile, max; µs).

Second table, the kill lines read per step: KL1 over every pinned piece (the probe's `kl1`: a
touching point's travel past its support over the step, along and across the pair's normal, no
travel allowed), its worst reading and the piece-steps over; KL5 at the steps a
verdict changed: the hull's kick (the second difference of its vertical momentum), the largest,
beside the largest change of a flipping piece's own vertical impulse on the hull (support patches
plus solver rows), and the largest kick at any step to compare.

Third table, who the kill lines read: KL1's steps by their worst travel, and the worst step's
piece (its support, its verdict the step before, its speed, the tank colliders on it); KL2 with
the hull at rest (under 0.05 m/s): verdict flips and piece-steps freed; KL5's flips past the line
(`HEAP-FLIP` lines) by direction (P pinned, F freed under a station, - neither), and the largest
with its impulse into the hull before and after (support, solver; N s) and the tank's rows on it.

Fourth table, where the probe prints it (`belly`): the hull's weight carried through its own
collision proxies, the share of its weight × the step at solver points on a tank collider that is
no belt face; backlog row `driving-22`'s question, whether the hull high-centres on the heap. Per
run: the largest share and its tick, the steps past a half, and the mean over the last second.
"""

import json
import sys

OVERLAP_SPEED = 1.25  # m/s, DESIGN section 7.
STATION_LAW_NS = 388.0  # DERIVED: 12.4 kN x 31.25 ms, the report's KL5.
AT_REST = 0.05  # m/s, the heap probe's rest speed (`REST_M_S`).

runs = {}
flips_past = {}
for line in open(sys.argv[1]):
    if line.startswith("HEAP "):
        r = json.loads(line[5:])
        runs.setdefault(r["case"], []).append(r)
    elif line.startswith("HEAP-FLIP "):
        r = json.loads(line[10:])
        flips_past.setdefault(r["case"], []).extend((r["t"], f) for f in r["flips"])


def stats(values):
    values = sorted(values)
    return (
        sum(values) / len(values),
        values[min(len(values) - 1, int(0.99 * len(values)))],
        values[-1],
    )


def fmt(d):
    return ", ".join(f"{k} {n}" for k, n in sorted(d.items())) or "none"


print("| run | steps | fastest piece (m/s, tick, phase), hull then | steps past hull + 1.25 m/s:"
      " count; verdicts; tank colliders touched | highest rise (m) | piece-steps freed | end:"
      " awake pieces, tank asleep | pin wall µs mean / p99 / max | pin CPU µs mean / p99 / max |")
print("|---|---|---|---|---|---|---|---|---|")
for case in sorted(runs):
    rows = sorted(runs[case], key=lambda r: r["t"])
    fast = max(rows, key=lambda r: r["fast"])
    past = [r for r in rows if r["fast"] > r["hull_v"] + OVERLAP_SPEED]
    verdicts = {}
    touched = {}
    for r in past:
        v = "pinned" if r["fast_pin"] else ("freed" if r["fast_freed"] else "neither")
        verdicts[v] = verdicts.get(v, 0) + 1
        for role in r["fast_tank"] or ["none"]:
            touched[role] = touched.get(role, 0) + 1
    rise = max(r["rise"] for r in rows)
    freed = sum(r["freed"] for r in rows)
    end = rows[-1]
    wall = stats([r["pin_us"] for r in rows])
    cpu = stats([r["pin_cpu_us"] for r in rows])
    print(
        f"| {case} | {len(rows)} | {fast['fast']:.2f} (t{fast['t']}, {fast['phase']}),"
        f" hull {fast['hull_v']:.2f} | {len(past)}; {fmt(verdicts)}; {fmt(touched)} | {rise:.3f} |"
        f" {freed} | {end['awake']}, {end['tank_asleep']} |"
        f" {wall[0]:.0f} / {wall[1]:.0f} / {wall[2]:.0f} | {cpu[0]:.0f} / {cpu[1]:.0f} / {cpu[2]:.0f} |"
    )

print()
print("| run | KL1: worst pinned point along; across (mm, tick) | travel (mm) |"
      " piece-steps over | KL5: steps with a change | largest kick there (N s, tick) | largest"
      " flipping piece's own step (N s) | largest kick at any step (N s, tick) |")
print("|---|---|---|---|---|---|---|---|")
for case in sorted(runs):
    rows = sorted(runs[case], key=lambda r: r["t"])
    by_t = {r["t"]: r for r in rows}

    def kick(t):
        if t - 2 not in by_t or t not in by_t:
            return None
        return abs(by_t[t]["py"] - 2.0 * by_t[t - 1]["py"] + by_t[t - 2]["py"])

    read = [r for r in rows if r["kl1"] is not None]
    if read:
        w = max(read, key=lambda r: r["kl1"][2])
        along, across, travel, _ = w["kl1"]
        kl1 = (f"{along * 1e3:.4f}; {across * 1e3:.4f} (t{w['t']}) |"
               f" {travel * 1e3:.4f} | {sum(r['kl1_over'] for r in rows)}")
    else:
        kl1 = "never pinned on a support | | 0"
    flips = [r for r in rows if r["flips"] > 0]
    kicks = [(kick(r["t"]), r["t"]) for r in flips if kick(r["t"]) is not None]
    worst = max(kicks, default=(0.0, None))
    own = max((r["flip_dj"] for r in flips), default=0.0)
    anyk = max(((kick(r["t"]), r["t"]) for r in rows if kick(r["t"]) is not None),
               default=(0.0, None))
    print(f"| {case} | {kl1} | {len(flips)} | {worst[0]:.0f} (t{worst[1]}) | {own:.0f} |"
          f" {anyk[0]:.0f} (t{anyk[1]}) |")
print()
print(f"KL5 line: {STATION_LAW_NS} N s.")
print()
print("| run | KL1 steps by worst travel: over 1 mm; over 10 mm | worst step's piece: support,"
      " verdict before, speed (m/s), tank colliders on it | KL2 at rest: steps; flips; freed |"
      " KL5 flips past the line, by direction | largest: tick, direction, before -> after"
      " (support, solver), tank rows (collider, overlap mm, N s) |")
print("|---|---|---|---|---|---|")
for case in sorted(runs):
    rows = sorted(runs[case], key=lambda r: r["t"])
    read = [r for r in rows if r["kl1"] is not None]
    over1 = sum(1 for r in read if r["kl1"][2] > 1e-3)
    over10 = sum(1 for r in read if r["kl1"][2] > 1e-2)
    who = "-"
    if read:
        w = max(read, key=lambda r: r["kl1"][2])["kl1_who"]
        tank = ", ".join(row[0] for row in w["rows"]) or "none"
        who = f"{w['support']}, {w['was']}, {w['v']:.2f}, {tank}"
    rest = [r for r in rows if r["hull_v"] < AT_REST]
    kl2 = f"{len(rest)}; {sum(r['flips'] for r in rest)}; {sum(r['freed'] for r in rest)}"
    past = flips_past.get(case, [])
    by_dir = {}
    for _, f in past:
        key = f"{f['from']}>{f['to']}"
        by_dir[key] = by_dir.get(key, 0) + 1
    if past:
        t, f = max(past, key=lambda p: abs(sum(p[1]["now"]) - sum(p[1]["was"])))
        rows_on = "; ".join(f"{row[0]} {row[1] * 1e3:.0f} {row[2]:.0f}" for row in f["rows"])
        largest = (f"t{t}, {f['from']}>{f['to']}, ({f['was'][0]:.0f}, {f['was'][1]:.0f}) ->"
                   f" ({f['now'][0]:.0f}, {f['now'][1]:.0f}), {rows_on}")
    else:
        largest = "-"
    print(f"| {case} | {over1}; {over10} | {who} | {kl2} | {fmt(by_dir)} | {largest} |")

if any("belly" in r for rows in runs.values() for r in rows):
    print()
    print("| run | hull proxies' share of the weight: largest (tick, phase) | steps past half |"
          " mean over the last 32 steps |")
    print("|---|---|---|---|")
    for case in sorted(runs):
        rows = sorted(runs[case], key=lambda r: r["t"])
        top = max(rows, key=lambda r: r["belly"])
        half = sum(1 for r in rows if r["belly"] > 0.5)
        tail = rows[-32:]
        print(f"| {case} | {top['belly']:.3f} (t{top['t']}, {top['phase']}) | {half} |"
              f" {sum(r['belly'] for r in tail) / len(tail):.3f} |")
