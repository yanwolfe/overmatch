"""The wall-release probe's reader (the game's environment destruction model, game state only).

python3 read_release.py blocks <probe jsonl>...   the first freed block of each start
python3 read_release.py table <probe jsonl>...    the same, one row each, and each drive's ranges
python3 read_release.py freed <probe jsonl>...    every block the bound freed in the first 0.5 s
python3 read_release.py fastest <probe jsonl>...  the bound-freed pieces of the first 1 s against 2V
python3 read_release.py second <probe jsonl>...   of those, the ones over 2V the hull did not touch
python3 read_release.py trace <probe jsonl>...    the first block's contacts in its launch step
python3 read_release.py early <probe jsonl>...    the hull-pressed blocks of the first 0.0625 s, any rate
python3 read_release.py steps <probe jsonl>...    the hull step by step from the first touch
python3 read_release.py breach <probe jsonl>...   cells the bound freed after the first touch
python3 read_release.py foot <census|-> <probe jsonl>...   pieces born overlapping the ground

The probe's lines are the wall-ram spring lane's (`read_wall.py` beside its probe): a piece row is
[entity, kg, centre of mass, v, w, KE J, fastest chunk m/s, fastest chunk rise m/s, external
acceleration m/s², {kind: [points, deepest overlap m, impulse on it N·s, work on it J, energy given
the pair J]}]; kinds hull and run (the tank), piece, standing (a cell of a standing construction),
static (the terrain). A piece is born at the step its birth line names: it left after the step
before, at rest, and that step's row is its first solve. A cell the bound freed is in the `freed`
line of that same step (`BoundAccount::freed`, written by `release` after the step before).

Readings, each from the piece's birth step (its launch) unless named:
  V        the hull's speed at the start of the launch step (the step before's end), m/s
  overlap  the hull's deepest overlap on the piece at the launch step's narrow phase, m
  ground   the terrain's deepest overlap on it, m; standing: points and their deepest overlap, m
           (0 when none overlaps: a freed piece's contact hull stands 1 mm back on its joint faces)
  e-speed  sqrt(2 KE / m) after the launch step, spin included, m/s; ceiling 2V (a much heavier
           body at V gives at most 2mV², elastic)
  ram      the energy the hull handed it: its impulse on the piece times the hull's mean velocity
           at the points, the work on the piece less the pair energy, J
  made     the pair energy of its contacts by kind, J: positive is energy the contact made
  J/2mV    the hull's impulse on it over the impulse of an elastic hit at V
  J/Jnet   the hull's impulse on it over its momentum after the step: far over 1 when other
           contacts (standing cells, the terrain) took most of what the hull pushed
"""
import json
import math
import re
import sys
from statistics import median

KINDS = ('hull', 'run', 'static', 'standing', 'piece')


def norm(v):
    return math.sqrt(sum(x * x for x in v))


class Run:
    def __init__(self, path):
        self.path = path
        self.name = path.rsplit('/', 1)[-1].removesuffix('.jsonl')
        self.steps, self.births, self.freed, self.traces = {}, [], {}, []
        self.first = None
        self.dt = None
        for line in open(path):
            line = re.sub(r'(?<=[:,\[])(-?)inf(?=[,\]}])', lambda m: m.group(1) + 'Infinity', line)
            d = json.loads(line)
            if 'start' in d:
                self.dt = d.get('dt')
            elif 'tank' in d:
                self.steps[d['step']] = d
            elif 'birth' in d:
                self.births.append(d)
            elif 'freed' in d:
                self.freed[d['step']] = [tuple(c) for c in d['freed']]
            elif 'trace' in d:
                self.traces.append(d)
            elif 'done' in d:
                self.first = d['first_touch']
        if self.dt is None:
            self.dt = next(iter(self.steps.values()))['dt']
        before = self.steps.get(self.first - 1) if self.first else None
        self.v_touch = norm(before['tank'][1]) if before else float('nan')

    def t(self, step):
        """Seconds from the first touch."""
        return (step - self.first) * self.dt

    def row(self, step, piece):
        s = self.steps.get(step)
        return next((r for r in s['p'] if r[0] == piece), None) if s else None

    def hull_speed_before(self, step):
        s = self.steps.get(step - 1)
        return norm(s['tank'][1]) if s else float('nan')

    def bound_births(self):
        """Pieces born from the structure holding a cell the bound freed, with their step."""
        out = []
        for b in self.births:
            if b['parent'] != -1:
                continue
            freed = {c for (_, c) in self.freed.get(b['step'], [])}
            if freed & set(b['chunks']):
                out.append(b)
        return out

    def structure_births(self):
        return [b for b in self.births if b['parent'] == -1]


def launch(run, b):
    """The piece's launch step reading (module doc), or None when it has no row there."""
    r = run.row(b['step'], b['birth'])
    if r is None:
        return None
    m = r[1]
    kinds = r[9]
    V = run.hull_speed_before(b['step'])
    ke = r[5]
    k = {kind: kinds.get(kind) for kind in KINDS}
    hull = k['hull']
    ram = (hull[3] - hull[4]) if hull else 0.0
    J = norm(hull[2]) if hull else 0.0
    before = run.steps.get(b['step'] - 1)
    hull_v = before['tank'][1] if before and before['tank'] else [0.0, 0.0, 0.0]
    v1 = r[3]
    along = (sum(a * c for a, c in zip(v1, hull_v)) / norm(hull_v)) if norm(hull_v) > 0 else float('nan')
    # The hull's travel over the step before the launch, the step in which the block was spent.
    earlier = run.steps.get(b['step'] - 2)
    travel = float('nan')
    if before and earlier and before['tank'] and earlier['tank'] and norm(hull_v) > 0:
        d = [p1 - p0 for p1, p0 in zip(before['tank'][0], earlier['tank'][0])]
        travel = sum(a * c for a, c in zip(d, hull_v)) / norm(hull_v)
    # The peak energy speed over the next 0.25 s, from the piece's rows.
    peak, peak_t = 0.0, 0.0
    for step in range(b['step'], b['step'] + int(round(0.25 / run.dt)) + 1):
        rr = run.row(step, b['birth'])
        if rr is None:
            continue
        e = math.sqrt(2 * rr[5] / rr[1])
        if e > peak:
            peak, peak_t = e, (step - b['step']) * run.dt
    return {
        'piece': b['birth'], 'step': b['step'], 't': run.t(b['step']), 'kg': m,
        'chunks': len(b['chunks']), 'V': V,
        'overlap': hull[1] if hull else None,
        'ground': k['static'][1] if k['static'] else None,
        'standing_n': k['standing'][0] if k['standing'] else 0,
        'standing_pen': k['standing'][1] if k['standing'] else None,
        'espeed': math.sqrt(2 * ke / m), 'peak': peak, 'peak_t': peak_t,
        'ke': ke, 'ceiling_ke': 2 * m * V * V, 'ram': ram,
        'made': {kind: (k[kind][4] if k[kind] else 0.0) for kind in KINDS},
        'work': {kind: (k[kind][3] if k[kind] else 0.0) for kind in KINDS},
        'J': J, 'J2mV': J / (2 * m * V) if V > 0 else float('nan'),
        'Jnet': m * norm(v1),
        'Jkind': {kind: (norm(k[kind][2]) if k[kind] else 0.0) for kind in KINDS},
        'along': along, 'speed': norm(v1), 'travel': travel,
        'vy': r[3][1], 'rise': r[7], 'fastest': r[6],
        'dv_up': {kind: (k[kind][2][1] / m if k[kind] else 0.0) for kind in KINDS},
    }


def first_block(run):
    """The block the hull pressed in the bound's first release: of the pieces born holding a
    cell the bound freed at the earliest such step, the one the hull pushed hardest; the
    heaviest when the hull touched none."""
    births = run.bound_births()
    if not births:
        return None, []
    step = min(b['step'] for b in births)
    at = [launch(run, b) for b in births if b['step'] == step]
    at = [x for x in at if x]
    if not at:
        return None, []
    pressed = [x for x in at if x['overlap'] is not None]
    pick = max(pressed, key=lambda x: x['J']) if pressed else max(at, key=lambda x: x['kg'])
    return pick, at


def fmt_block(x):
    ov = f"{x['overlap']:.3f}" if x['overlap'] is not None else '-'
    gr = f"{x['ground']:.3f}" if x['ground'] is not None else '-'
    sp = f"{x['standing_pen']:+.3f}" if x['standing_pen'] is not None else '-'
    made = ' '.join(f"{k}{x['made'][k]:+.0f}" for k in KINDS if x['made'][k])
    return (f"+{x['t']:.3f}s {x['kg']:.0f}kg/{x['chunks']}ch V {x['V']:.2f} | overlap {ov} ground {gr} "
            f"standing {x['standing_n']}@{sp} | e-speed {x['espeed']:.2f} (2V {2 * x['V']:.2f}, "
            f"x{x['espeed'] / (2 * x['V']) if x['V'] else float('nan'):.2f}) peak {x['peak']:.2f} at "
            f"+{x['peak_t']:.3f}s | KE {x['ke']:.0f} vs ceiling {x['ceiling_ke']:.0f} J "
            f"(x{x['ke'] / x['ceiling_ke'] if x['ceiling_ke'] else float('nan'):.2f}), ram {x['ram']:.0f} J "
            f"(KE/ram {x['ke'] / x['ram'] if x['ram'] > 0 else float('nan'):.2f}) | J/2mV {x['J2mV']:.2f} "
            f"J/Jnet {x['J'] / x['Jnet'] if x['Jnet'] > 0 else float('nan'):.1f} (standing {x['Jkind']['standing']:.0f}, "
            f"static {x['Jkind']['static']:.0f} N·s) | v {x['speed']:.2f}, along the hull {x['along']:+.2f}, "
            f"up {x['vy']:+.2f} | made {made}")


def cmd_blocks(runs):
    for run in runs:
        pick, at = first_block(run)
        if pick is None:
            print(f"{run.name:28s} touch {run.v_touch:.2f} dt {run.dt:.5f}: no block freed by the bound")
            continue
        print(f"{run.name:28s} touch {run.v_touch:.2f} dt {run.dt:.5f}: {len(at)} pieces at the first release; "
              f"first block {fmt_block(pick)}")


def cmd_table(runs):
    """The first block of each start, one compact row, then each label's ranges."""
    print('run | touch m/s | V m/s | kg | overlap m | hull travel over the spent step m | e-speed/2V | '
          'KE/ceiling | KE/ram | J/2mV | J/Jnet | v along the hull m/s | made by the hull, standing cells, terrain kJ')
    groups = {}
    for run in runs:
        pick, _ = first_block(run)
        if pick is None:
            print(f"{run.name:24s} | none")
            continue
        x = pick
        ov = x['overlap'] if x['overlap'] is not None else 0.0
        row = {
            'touch': run.v_touch, 'V': x['V'], 'kg': x['kg'], 'overlap': ov,
            'ratio': x['espeed'] / (2 * x['V']), 'ceil': x['ke'] / x['ceiling_ke'],
            'ram': x['ke'] / x['ram'] if x['ram'] > 0 else float('nan'), 'J2mV': x['J2mV'],
            'Jnet': x['J'] / x['Jnet'] if x['Jnet'] > 0 else float('nan'), 'along': x['along'],
        }
        label = run.name.split('-')[2] + '-' + run.name.split('-', 3)[3]
        groups.setdefault(label, []).append(row)
        row['travel'] = x['travel']
        print(f"{run.name:24s} | {row['touch']:.2f} | {x['V']:.2f} | {x['kg']:.0f} | {ov:.3f} | {x['travel']:.3f} | {row['ratio']:.2f} | "
              f"{row['ceil']:.2f} | {row['ram']:.2f} | {row['J2mV']:.1f} | {row['Jnet']:.1f} | {x['along']:+.2f} | "
              f"{x['made']['hull'] / 1e3:+.1f} {x['made']['standing'] / 1e3:+.1f} {x['made']['static'] / 1e3:+.1f}")
    print('label | starts | touch | V | overlap | travel | e-speed/2V | KE/ram | J/Jnet  (min to max)')
    for label, rows in groups.items():
        def rng(key, f='.2f'):
            vs = [r[key] for r in rows]
            return f"{min(vs):{f}} to {max(vs):{f}}"
        print(f"{label:16s} | {len(rows)} | {rng('touch')} | {rng('V')} | {rng('overlap', '.3f')} | "
              f"{rng('travel', '.3f')} | {rng('ratio')} | "
              f"{rng('ram')} | {rng('Jnet', '.1f')}")


def cmd_freed(runs, until=0.5):
    for run in runs:
        print(f"== {run.name}: touch {run.v_touch:.2f} m/s, dt {run.dt:.5f}")
        for b in run.bound_births():
            if run.t(b['step']) > until:
                continue
            x = launch(run, b)
            if x:
                print('  ' + fmt_block(x))


def cmd_fastest(runs, until=1.0):
    """Of the pieces the bound freed by `until` s after the first touch: how many, how many left
    faster than twice the hull's speed, and the fastest against it."""
    print(f'run, touch m/s | bound-freed pieces by {until} s, of them over 2V | the fastest: e-speed/2V, kg, overlap m, t s')
    for run in runs:
        xs = [x for x in (launch(run, b) for b in run.bound_births() if run.t(b['step']) <= until) if x]
        if not xs:
            print(f"{run.name:28s} {run.v_touch:.2f} | none")
            continue
        over = sum(1 for x in xs if x['espeed'] > 2 * x['V'])
        top = max(xs, key=lambda x: x['espeed'] / (2 * x['V']) if x['V'] > 0 else 0)
        ov = f"{top['overlap']:.3f}" if top['overlap'] is not None else '-'
        print(f"{run.name:28s} {run.v_touch:.2f} | {len(xs)} {over} | {top['espeed'] / (2 * top['V']):.2f} "
              f"{top['kg']:.0f} {ov} +{top['t']:.3f}")


def cmd_steps(runs, after=0.1875):
    """The hull step by step from the step before the first touch: its speed at the step's end, how
    far it moved over the step along its velocity against speed times step, its contact points on
    standing cells and pieces, its deepest overlap on each at the step's narrow phase, and the cells
    the bound freed after the step before (born at this step)."""
    for run in runs:
        print(f"== {run.name}: dt {run.dt:.5f} s")
        print('  step, t s | speed m/s | travel m (speed x step m) | points | overlap on standing, on pieces m | freed')
        for s in range(run.first - 1, run.first + int(round(after / run.dt)) + 1):
            d, p = run.steps.get(s), run.steps.get(s - 1)
            if not d or not d['tank'] or not p or not p['tank']:
                continue
            v = d['tank'][1]
            moved = [a - b for a, b in zip(d['tank'][0], p['tank'][0])]
            travel = sum(a * c for a, c in zip(moved, v)) / norm(v) if norm(v) > 0 else float('nan')
            mean = 0.5 * (norm(v) + norm(p['tank'][1])) * run.dt
            print(f"  {s} {run.t(s):+.4f} | {norm(v):.2f} | {travel:.3f} ({mean:.3f}) | {d['touch'][0]} | "
                  f"{d['hull_pen'][0]:.3f} {d['hull_pen'][1]:.3f} | {len(run.freed.get(s, []))}")


def cmd_early(runs, until=0.0625):
    """The blocks the hull pressed at their launch in the first `until` s after the first touch (two
    32 Hz steps), whatever the rate: how many, their overlap, the most of them over 2V; and the
    fastest piece of any kind by 0.25 s."""
    print(f'run, dt | hull-pressed blocks launched by {until} s: count, overlap m (min to max), e-speed/2V '
          f'(min to max), KE/ram (max) | fastest piece by 0.25 s: e-speed m/s, kg, pressed by the hull')
    for run in runs:
        xs = [x for x in (launch(run, b) for b in run.bound_births() if run.t(b['step']) <= until + 1e-9) if x]
        pressed = [x for x in xs if x['overlap'] is not None]
        everyone = [x for x in (launch(run, b) for b in run.structure_births() if run.t(b['step']) <= 0.25) if x]
        top = max(everyone, key=lambda x: x['espeed']) if everyone else None
        if pressed:
            ov = [x['overlap'] for x in pressed]
            ratio = [x['espeed'] / (2 * x['V']) for x in pressed]
            ram = max((x['ke'] / x['ram'] for x in pressed if x['ram'] > 0), default=float('nan'))
            head = (f"{len(pressed)}, {min(ov):.3f} to {max(ov):.3f}, {min(ratio):.2f} to {max(ratio):.2f}, "
                    f"{ram:.2f}")
        else:
            head = 'none'
        tail = (f"{top['espeed']:.2f}, {top['kg']:.0f}, {'yes' if top['overlap'] is not None else 'no'}"
                if top else '-')
        print(f"{run.name:24s} {run.dt:.5f} | {head} | {tail}")


def cmd_second(runs, until=1.0):
    """The pieces the bound freed by `until` s that left faster than twice the hull's speed with no
    hull contact in their launch step: how many, and the fastest with the work each kind did on it."""
    for run in runs:
        xs = [x for x in (launch(run, b) for b in run.bound_births() if run.t(b['step']) <= until) if x]
        over = [x for x in xs if x['espeed'] > 2 * x['V'] and x['overlap'] is None]
        if not over:
            print(f"{run.name:24s} none")
            continue
        top = max(over, key=lambda x: x['espeed'])
        made = ' '.join(f"{k}{v / 1e3:+.2f}" for k, v in top['made'].items() if v)
        work = ' '.join(f"{k}{v / 1e3:+.2f}" for k, v in top['work'].items() if v)
        print(f"{run.name:24s} {len(over)}; fastest {top['espeed']:.2f} m/s ({top['kg']:.0f} kg, +{top['t']:.3f} s, "
              f"hull at {top['V']:.2f}, up {top['vy']:+.2f}) | work on it kJ {work} | made kJ {made}")


def cmd_trace(runs):
    """The first block's launch step, every solver contact on it (the probe's trace lines): kind,
    normal from the other body into it, overlap at the narrow phase, closing speed, warm-start
    impulse, normal impulse over the step, pair energy."""
    for run in runs:
        pick, _ = first_block(run)
        if pick is None:
            continue
        print(f"== {run.name}: piece {pick['piece']} at step {pick['step']}")
        for line in open(run.path):
            if '"trace"' not in line:
                continue
            line = re.sub(r'(?<=[:,\[])(-?)inf(?=[,\]}])', lambda m: m.group(1) + 'Infinity', line)
            d = json.loads(line)
            if d['trace'] != pick['piece'] or d['step'] != pick['step']:
                continue
            print('  kind | normal | overlap m | closing m/s | warm N·s | Jn N·s | pair energy J')
            for c in d['contacts']:
                if c['Jn'] == 0 and c['pen'] <= 0:
                    continue
                n = ' '.join(f"{x:+.2f}" for x in c['n'])
                print(f"  {c['kind']} | {n} | {c['pen']:+.3f} | {c['closing']:.2f} | {c['warm']:.0f} | "
                      f"{c['Jn']:.0f} | {c['pair_work']:+.0f}")


def cmd_breach(runs):
    print('run, touch m/s, dt s | bound-freed cells by 0.125, 0.25, 0.5, 1 s after the first touch; per step in the first '
          '0.125 s; per second over 1 s | steps the hull touched in the first 1 s | births from the structure by 1 s')
    for run in runs:
        counts = {}
        for limit in (0.125, 0.25, 0.5, 1.0):
            counts[limit] = sum(len(cells) for step, cells in run.freed.items()
                                if 0 < run.t(step) <= limit + 1e-9)
        steps_125 = int(round(0.125 / run.dt))
        touched = sum(1 for step, s in run.steps.items()
                      if 0 <= run.t(step) < 1.0 and (s['touch'][0] > 0 or s['touch'][1] > 0))
        births = sum(1 for b in run.structure_births() if 0 < run.t(b['step']) <= 1.0)
        print(f"{run.name:28s} {run.v_touch:.2f} {run.dt:.5f} | {counts[0.125]} {counts[0.25]} {counts[0.5]} "
              f"{counts[1.0]} | {counts[0.125] / steps_125:.2f} per step | {counts[1.0]:.0f}/s | "
              f"{touched} of {int(round(1 / run.dt))} | {births}")


def foot_chunks(census):
    """The chunks of every placed construction that reach under the ground and that the soil does
    not hold, by (construction ordinal, chunk), from a census (read_census.py)."""
    ordinal, loose = {}, set()
    rows = [json.loads(line) for line in open(census)]
    for d in rows:
        if 'construction' in d:
            ordinal[d['construction']] = d['ordinal']
    for d in rows:
        if 'chunk' in d and not d['buried']:
            loose.add((ordinal[d['instance']], d['chunk']))
    return loose


def cmd_foot(runs, census=None):
    """Every piece born from the structure whose first solve met the terrain overlapping it; with a
    census, only the pieces holding a foot chunk (one under the ground that the soil does not hold).
    vy is the piece's vertical speed after its launch step, rise its fastest chunk's; dv up is each
    kind's impulse on it, upward, over its mass."""
    loose = foot_chunks(census) if census else None
    print('run, t s, kg, chunks | ground overlap m | vy, rise m/s | dv up by kind m/s | energy the terrain '
          'contact made J')
    rows = []
    for run in runs:
        for b in run.structure_births():
            if loose is not None and not any((b['construction'], c) in loose for c in b['chunks']):
                continue
            x = launch(run, b)
            if not x or x['ground'] is None or x['ground'] <= 0:
                continue
            rows.append((run.name, x))
            ups = ' '.join(f"{k}{v:+.1f}" for k, v in x['dv_up'].items() if abs(v) >= 0.05)
            print(f"{run.name:28s} +{x['t']:.3f} {x['kg']:.0f}kg/{x['chunks']} | {x['ground']:.3f} | "
                  f"{x['vy']:+.2f} {x['rise']:+.2f} | {ups} | {x['made']['static']:+.0f}")
    if rows:
        g = [x['ground'] for _, x in rows]
        vy = [x['vy'] for _, x in rows]
        print(f"{len(rows)} pieces: ground overlap median {median(g):.3f} max {max(g):.3f} m; vy median "
              f"{median(vy):+.2f}, range {min(vy):+.2f} to {max(vy):+.2f} m/s; fastest chunk rising at most "
              f"{max(x['rise'] for _, x in rows):+.2f} m/s")
    return rows


if __name__ == '__main__':
    cmd = sys.argv[1]
    if cmd == 'foot':
        # python3 read_release.py foot <census jsonl | -> <probe jsonl>...
        census = None if sys.argv[2] == '-' else sys.argv[2]
        cmd_foot([Run(p) for p in sys.argv[3:]], census)
    else:
        runs = [Run(p) for p in sys.argv[2:]]
        {'blocks': cmd_blocks, 'table': cmd_table, 'freed': cmd_freed, 'fastest': cmd_fastest,
         'second': cmd_second, 'trace': cmd_trace, 'early': cmd_early, 'steps': cmd_steps,
         'breach': cmd_breach}[cmd](runs)
