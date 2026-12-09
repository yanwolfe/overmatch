"""The heap check's reading (the game's track and rubble physics, game state only):

python3 heap_read.py today=heap-today.jsonl p0.5=heap-p0.5.jsonl p0.8=heap-p0.8.jsonl > heap-table.txt

Each file holds the 48-start heap probe's SOFTRUN records (`c5b10112a`'s probe on rubble_climb's
house heap), seeds 0 to 11 of the pivot and the straight, sorted by case and seed (`run_heap.sh`
writes the logs). `heap-today.jsonl` is this lane's rerun of today's bake, which reads the same as
the mass-scaling lane's `phase-1.jsonl` (`c0938976d`) at 1x; the others are the coarse bakes. Per
case, medians [quartiles] over the starts:

- the heap: its loose pieces at the drive, their total and mean mass, and the house's sleep after
  its fall (one heap per bake: every start settles the same collapse before its nudge);
- the fastest piece a track collider bore on, over the whole start and in the drive;
- the hull's rise over its ride before the drive, in the drive;
- the tank's weight in the drive by what carries it: the belts' sampled support (ground), the
  runs on pieces, the bump stops on pieces, the hull's underside on pieces;
- the heap's sleep after the stop begins, within the probe's 30 s;
- the drive's mean contact constraints per step and the pieces in the tank's awake island."""
import json
import statistics
import sys


def quart(values, fmt='.3g'):
    v = [x for x in values if x is not None]
    if not v:
        return '-'
    if len(v) < 3:
        return ', '.join(f'{x:{fmt}}' for x in v)
    q = statistics.quantiles(v, n=4)
    return f'{statistics.median(v):{fmt}} [{q[0]:{fmt}}, {q[2]:{fmt}}]'


def speed(v):
    return sum(x * x for x in v) ** 0.5


for arg in sys.argv[1:]:
    label, path = arg.split('=', 1)
    rows = [json.loads(line.removeprefix('SOFTRUN ')) for line in open(path) if line.strip()]
    census = {json.dumps(r['pieces_at_drive'], sort_keys=True) for r in rows}
    sleeps = {(r['heap_asleep_after_s'], r['heap_awake_at_drive']) for r in rows}
    print(f'== {label} ({path}): {len(rows)} starts, seeds {sorted({r["seed"] for r in rows})}')
    for c in sorted(census):
        p = json.loads(c)
        q1, med, q3, top = p['mass_kg']
        print(f"  loose pieces at the drive: {p['count']}, total {p['total_kg']:.0f} kg, mean "
              f"{p['total_kg'] / p['count']:.1f} kg; mass q1/median/q3/max {q1:.1f} / {med:.1f} / "
              f"{q3:.1f} / {top:.0f} kg")
    print(f'  the house heap asleep after its fall (s), awake pieces at the drive: {sorted(sleeps)}')
    for case in sorted({r['case'] for r in rows}):
        starts = [r for r in rows if r['case'] == case]
        d = [r['drive'] for r in starts]
        print(f'-- {case} ({len(starts)} starts)')
        fast = [speed(r['throw']['v_after']) if r.get('throw') else 0.0 for r in starts]
        phases = {}
        for r in starts:
            for phase, t in r['throws'].items():
                if t and (t['tick'], t['v_after']) == (r['throw']['tick'], r['throw']['v_after']):
                    phases[phase] = phases.get(phase, 0) + 1
                    break
        print(f'  fastest piece, whole start (m/s): {quart(fast)}, max {max(fast):.3g}; '
              f'over 2 m/s {sum(f > 2 for f in fast)}/{len(fast)}; its mass (kg) '
              f"{quart([r['throw']['mass'] for r in starts if r.get('throw')])}; its phase {phases}")
        dp = [x['piece_speed_peak_m_s'] for x in d]
        drive = [r['throws']['drive'] for r in starts if r['throws'].get('drive')]
        print(f'  fastest piece, drive (m/s): {quart(dp)}, max {max(dp):.3g}; '
              f'over 2 m/s {sum(f > 2 for f in dp)}/{len(dp)}; its mass (kg) '
              f"{quart([t['mass'] for t in drive])}")
        print(f"  hull rise in the drive (m): {quart([x['rise_max_m'] for x in d])}; heave peak "
              f"(m/s2): {quart([x['heave_m_s2'][0] for x in d])}")
        w = {k: [100 * x['weight_share'][k] for x in d] for k in ('sampled', 'run', 'stop', 'hull')}
        print(f"  weight in the drive (%): ground {quart(w['sampled'])}; runs on pieces "
              f"{quart(w['run'])}; bump stops {quart(w['stop'])}; underside {quart(w['hull'])}")
        heap = [r.get('heap_asleep_after_stop_s') for r in starts]
        print(f'  heap asleep after the stop begins: {sum(h is not None for h in heap)}/{len(heap)} '
              f'within 30 s, at (s) {quart(heap)}; awake pieces at the end '
              f"{quart([r['awake_at_end'] for r in starts])}")
        print(f"  drive, per step: constraints {quart([x['counts']['constraints'][0] for x in d])}; "
              f"pieces in the tank's island {quart([x['counts']['island_pieces'][0] for x in d])}")
