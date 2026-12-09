"""The ram check's reading (the game's destruction model, game state only):

python3 ram_read.py today=ram-today.jsonl p0.5=ram-p0.5.jsonl p0.8=ram-p0.8.jsonl > ram-table.txt

Each file is `ram_extract.py`'s cut of one run of `run_ram.sh`. Per stats line (5 s periods from
the recorder's start, the drive's tick zero): the tank's distance from its spawn point and forward
speed at the period's end; house_0026's fallen chunks of its total and its loose pieces awake,
asleep and frozen (the recorder's census of that house alone); the server's cumulative cracked and
separated joints and departed chunks (every construction). Then the tank's fastest forward speed
before anything first slows it and where, and the recorded ticks' wall cost (`tick_us`, the whole
server tick; `physics_us` inside it), over the run and over the house_0026 window, from that first
slowing to 16 s, before the tank meets anything else in any of the three runs. Local and
indicative: one run on the owner's Mac, release build."""
import json
import math
import sys

for arg in sys.argv[1:]:
    label, path = arg.split('=', 1)
    lines = [json.loads(line) for line in open(path)]
    ticks = [t for d in lines for t in d['ticks']]
    spawn = ticks[0][1:3]
    print(f'== {label} ({path})')
    for d in lines:
        t, c, h = d['ticks'][-1], d['construction'], d['target']
        print(f"  to {d['elapsed_s']:5.1f} s: tank {math.dist(t[1:3], spawn):5.1f} m out at "
              f"{t[3]:5.2f} m/s; {h['id']} fallen {h['falls']}/{h['chunks']}, loose awake/asleep/"
              f"frozen {h['awake']}/{h['sleeping']}/{h['frozen']}; all constructions: joints "
              f"cracked {c['cracked_joints']}, separated {c['separated_joints']}, chunks departed "
              f"{c['departed_chunks']}")
    peak = 0
    for i, t in enumerate(ticks):
        if t[3] >= ticks[peak][3]:
            peak = i
        elif ticks[peak][3] - t[3] > 0.5:
            break
    v = ticks[peak][3]
    print(f'  fastest before the first slowing: {v:.2f} m/s ({v * 3.6:.1f} km/h) at tick '
          f'{ticks[peak][0]}, {math.dist(ticks[peak][1:3], spawn):.1f} m out')
    for name, window in (('whole run', ticks), ('house_0026 window', ticks[peak:16 * 32])):
        for column, key in ((4, 'tick_us'), (5, 'physics_us')):
            w = sorted(t[column] for t in window)
            print(f'  {key}, {name}, {len(w)} ticks: mean {sum(w) / len(w):.0f}, '
                  f'p95 {w[int(0.95 * (len(w) - 1))]:.0f}, max {w[-1]:.0f}')
