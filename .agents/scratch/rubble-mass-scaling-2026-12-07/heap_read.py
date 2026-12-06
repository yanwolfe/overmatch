"""The heap runs' reading: python3 heap_read.py heap-1.jsonl heap-16.jsonl > heap-table.txt

One SOFTRUN record per start (the 48-start probe at this lane's instrument commit, on
rubble_climb's house heap): every loose piece's mass and inertia at 1 or 16 times (the record's
`scale`), the pivot and the straight, 48 nudged starts each. Medians [quartiles] over the starts.

- The fastest piece of a start: the fastest piece a track collider (run or bump stop) bore on, over the
  whole start (approach, drive and stop; the record's `throw`), and over the drive alone.
- The ride: the hull's rise over its ride before the drive, and the heave peak, over the drive.
- The weight's carriers, each over the tank's weight: the belts' sampled support (ground), the runs
  on loose pieces, the bump stops on loose pieces, and the hull's underside on loose pieces; as means over
  the drive, and over the half second at rest on the heap before the pivot (the pivot only).
- The counts, per step, as each start's mean and peak over the drive.
- The heap's sleep: after the house falls (before the drive), and after the stop begins.

A third argument, the slice 2 lane's probe-support-base.jsonl, checks the 1x records against it."""
import json
import statistics
import sys


def quart(values, fmt='.3g'):
    v = [x for x in values if x is not None]
    if not v:
        return '-'
    if len(v) == 1:
        return f'{v[0]:{fmt}}'
    q = statistics.quantiles(v, n=4)
    return f'{statistics.median(v):{fmt}} [{q[0]:{fmt}}, {q[2]:{fmt}}]'


def speed(v):
    return sum(x * x for x in v) ** 0.5


def load(path):
    # The slice 2 lane's records keep the probe's `SOFTRUN ` prefix.
    return [json.loads(line.removeprefix('SOFTRUN ')) for line in open(path) if line.strip()]


COUNTS = ['run_constraints', 'run_touching', 'island_pieces', 'island_bodies', 'island_contacts',
          'awake_islands', 'largest_island_bodies', 'constraints', 'touching', 'pairs',
          'broad_phase_candidates']

paths = sys.argv[1:3]
for path in paths:
    rows = load(path)
    scale = {r.get('scale') for r in rows}
    print(f'== {path}: scale {scale}, {len(rows)} starts')
    census = {json.dumps(r['pieces_at_drive'], sort_keys=True) for r in rows}
    print(f'  loose pieces at the drive (count, mass kg at q1/median/q3/max, total kg): {census}')
    sleeps = sorted({(r['heap_asleep_after_s'], r['heap_awake_at_drive']) for r in rows}, key=str)
    print(f'  heap asleep after the house falls (s), awake pieces at the drive: {sleeps}')
    for case in sorted({r['case'] for r in rows}):
        starts = [r for r in rows if r['case'] == case]
        d = [r['drive'] for r in starts]
        print(f'-- {case} ({len(starts)} starts)')
        if case == 'straight':
            print(f"  crossed: {sum(bool(r.get('crossed')) for r in starts)}/{len(starts)}")
        else:
            for k in ('reached_middle', 'parked', 'rested'):
                print(f"  {k}: {sum(bool(r.get(k)) for r in starts)}/{len(starts)}")
        fast = [speed(r['throw']['v_after']) if r.get('throw') else 0.0 for r in starts]
        print(f"  fastest piece, whole start (m/s): {quart(fast)}, max {max(fast):.3g}; "
              f"starts over 2 m/s {sum(f > 2 for f in fast)}/{len(fast)}")
        phases = {}
        for r in starts:
            t = r.get('throw')
            if t:
                a = r.get('approach', {}).get('ticks', 0)
                p = 'approach' if t['tick'] < a else 'drive' if t['tick'] < a + r['drive']['ticks'] else 'stop'
                phases[p] = phases.get(p, 0) + 1
        print(f'    its phase: {phases}; its mass (kg): '
              f"{quart([r['throw']['mass'] for r in starts if r.get('throw')])}")
        dp = [x['piece_speed_peak_m_s'] for x in d]
        print(f'  fastest piece, drive (m/s): {quart(dp)}, max {max(dp):.3g}; '
              f'starts over 2 m/s {sum(f > 2 for f in dp)}/{len(dp)}')
        print(f"  hull rise max (m): {quart([x['rise_max_m'] for x in d])}; "
              f"heave peak (m/s2): {quart([x['heave_m_s2'][0] for x in d])}")
        w = {k: [x['weight_share'][k] for x in d] for k in ('sampled', 'run', 'stop', 'hull')}
        belts = [a + b for a, b in zip(w['sampled'], w['run'])]
        print(f"  drive, weight on: belts {quart(belts)} (sampled {quart(w['sampled'])}, runs on "
              f"pieces {quart(w['run'])}); stops {quart(w['stop'])}; underside {quart(w['hull'])}")
        print(f"  drive, underside's share of the lift from pieces: "
              f"{quart([x['roles']['hull']['lift_share'] for x in d])}")
        for at in ('on_heap', 'asleep'):
            rest = [r[at] for r in starts if r.get(at)]
            if not rest:
                continue
            share = lambda f: [f(x) / x['weight_n'] for x in rest]
            print(f"  {at}, weight on: belts {quart(share(lambda x: x['support_up_n'] + x['lift_n'][1]))} "
                  f"(sampled {quart(share(lambda x: x['support_up_n']))}, runs on pieces "
                  f"{quart(share(lambda x: x['lift_n'][1]))}); stops "
                  f"{quart(share(lambda x: x['lift_n'][0]))}; underside "
                  f"{quart(share(lambda x: x['lift_n'][2]))}")
        for name in COUNTS:
            print(f"  drive {name}: mean {quart([x['counts'][name][0] for x in d])}, "
                  f"peak {quart([x['counts'][name][1] for x in d])}")
        heap = [r.get('heap_asleep_after_stop_s') for r in starts]
        tank = [r.get('sleep_after_stop_s') for r in starts]
        print(f"  after the stop begins: heap asleep in {sum(h is not None for h in heap)}/{len(heap)}"
              f" starts within 30 s, at (s) {quart(heap)}; tank asleep in "
              f"{sum(t is not None for t in tank)}, at (s) {quart(tank)}, within 15 s in "
              f"{sum(t is not None and t <= 15 for t in tank)}; awake pieces at the end "
              f"{quart([r['awake_at_end'] for r in starts])}")

if len(sys.argv) > 3:
    base = {(r['case'], r['seed']): r for r in load(sys.argv[3])}
    mine = {(r['case'], r['seed']): r for r in load(paths[0])}
    keys = [('throw', 'v_after'), ('drive', 'heave_m_s2'), ('drive', 'rise_max_m'),
            ('drive', 'piece_speed_peak_m_s'), ('drive', 'points_mean'), ('on_heap',)]
    same = {k: 0 for k in keys}
    for start, r in mine.items():
        b = base[start]
        for k in keys:
            x, y = r, b
            for part in k:
                x, y = (x or {}).get(part), (y or {}).get(part)
            same[k] += x == y
    print(f'== {paths[0]} against {sys.argv[3]}: starts equal bit for bit, of {len(mine)}')
    for k, n in same.items():
        print(f"  {'.'.join(k)}: {n}")
