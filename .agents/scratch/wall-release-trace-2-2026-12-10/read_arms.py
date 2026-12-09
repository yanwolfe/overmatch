"""The wall-release trace's second round, its reader (the game's environment destruction model, game
state only).

python3 read_arms.py table <runs dir> <census jsonl>   one row per arm and start
python3 read_arms.py over <runs dir> <census jsonl>    every piece over 2V by 1 s, and what launched it
python3 read_arms.py first <runs dir> <census jsonl>   each start's first block, the same reading
python3 read_arms.py chunk <runs dir> <census jsonl> <chunk>   the piece that carries a chunk away

Runs are `<drive>-<arm>.jsonl` (the probe) beside `<drive>-<arm>-trace.jsonl` (the trace), as
run_batch.sh leaves them; arms stock, e, f, g; drives the wall-release probe's end-0/1/2-full and
face-0/1/2-full. The probe's readings are its `launch` (`../wall-release-probe-2026-12-10/
read_release.py`): V the hull's speed at the start of a piece's first step, e-speed sqrt(2 KE / m)
after it, spin included; a piece is untouched when the hull holds no contact on it in that step.
Pieces are the ones the bound freed by 1 s after the first touch.

What launched a piece is read from its first step in the trace (`../wall-release-trace-2026-12-10/
read_trace.py` reads the lines): d is its velocity at the step's end, unit; each contact group's
impulse on it, as held after each pass of each substep, gives the group's change of its velocity
along d in that pass (m/s): the warm start re-applies what the group held at the substep before's
end, the biased and relax passes add to it, restitution after the last substep. Groups: the other
body's kind (hull, run: the tank's belt; piece, first: a piece in its first step; static: the
terrain), and for a standing cell `rigid` (no bound and no limiter names the point) or `bounded`,
`-buried` when the census marks its chunk buried. The limiter's take-back is what it cut below both
what a point held before the pass and what the solver found in it, min(found, held) - kept, N·s, by
pass; a fall the solver makes itself (found < held) is not the limiter's and is not counted.
"""
import json
import math
import os
import sys
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '..', 'wall-release-trace-2026-12-10'))
sys.path.insert(0, os.path.join(HERE, '..', 'wall-release-probe-2026-12-10'))
from read_release import Run, launch, first_block, norm  # noqa: E402
from read_trace import load, Contact, dot, unit  # noqa: E402

ARMS = ('stock', 'e', 'f', 'g')
DRIVES = ('end-0-full', 'end-1-full', 'end-2-full', 'face-0-full', 'face-1-full', 'face-2-full')
PASSES = ('warm', 'biased', 'relax', 'rest')
UNTIL = 1.0


def buried_chunks(census):
    ordinal, buried = {}, set()
    rows = [json.loads(line) for line in open(census)]
    for d in rows:
        if 'construction' in d:
            ordinal[d['construction']] = d['ordinal']
    for d in rows:
        if 'chunk' in d and d['buried']:
            buried.add((ordinal[d['instance']], d['chunk']))
    return buried


class Arm:
    """One start's probe and trace."""

    def __init__(self, runs, drive, arm):
        self.name = f'{drive}-{arm}'
        self.run = Run(os.path.join(runs, f'{self.name}.jsonl'))
        self.trace = load(os.path.join(runs, f'{self.name}-trace.jsonl'))
        self.by_tick = {st['head']['tick']: st for st in self.trace.values()}
        self.house = next(c for cells in self.run.freed.values() for (c, _) in cells) if self.run.freed else None

    def pieces(self):
        run = self.run
        xs = [launch(run, b) for b in run.bound_births() if run.t(b['step']) <= UNTIL + 1e-9]
        return [x for x in xs if x]

    def hull(self, after):
        s = self.run.steps.get(self.run.first + int(round(after / self.run.dt)))
        return norm(s['tank'][1]) if s and s['tank'] else float('nan')

    def freed(self, buried):
        cells = [(c, k) for step, got in self.run.freed.items() if 0 < self.run.t(step) <= UNTIL + 1e-9
                 for (c, k) in got]
        return len(cells), sum(1 for cell in cells if cell in buried)

    def first_step(self, x):
        return self.by_tick.get(self.run.steps[x['step']]['tick'])


def group_of(con, rows, buried, house):
    if con.kind != 'standing':
        return con.kind
    rigid = not any(con.limited) and all(q[1] is None for q in rows)
    tag = 'rigid' if rigid else 'bounded'
    return tag + ('-buried' if (house, con.cell) in buried else '')


def attribute(st, piece, buried, house):
    """What launched `piece` in its first step `st` (module doc)."""
    cons = {cid: Contact(c, piece) for cid, c in st['cons'].items() if piece in (c['b'][0], c['b'][4])}
    rows0 = {cid: pts for cid, pts in st['ph'][0]['c'] if cid in cons}
    groups = {cid: group_of(con, rows0[cid], buried, house) for cid, con in cons.items()}
    end = next(e for e in st['end']['end'] if e[0] == piece)
    m, v = end[2], end[3]
    d = unit(v) if norm(v) > 1e-3 else [1.0, 0.0, 0.0]
    phases = {(ph['sub'], ph['ph']): ph for ph in st['ph']}

    def held(ph):
        out = defaultdict(float)
        for cid, pts in ph['c']:
            if cid in cons:
                for q in pts:
                    jn, jf = cons[cid].on_block(q)
                    out[groups[cid]] += dot(jn, d) + dot(jf, d)
        return out

    gains = defaultdict(float)  # (group, sub, pass) -> m/s along d
    subs = max(sub for sub, _ in phases)
    for sub in range(1, subs + 1):
        h = [held(phases[(sub, p)]) for p in (0, 1, 2, 3)]
        for g in set().union(*h):
            gains[(g, sub, 'warm')] += h[0][g] / m
            gains[(g, sub, 'biased')] += (h[2][g] - h[1][g]) / m
            gains[(g, sub, 'relax')] += (h[3][g] - h[2][g]) / m
    if (subs, 4) in phases:
        last, rest = held(phases[(subs, 3)]), held(phases[(subs, 4)])
        for g in set(last) | set(rest):
            gains[(g, subs, 'rest')] += (rest[g] - last[g]) / m
    by_group, by_pass, jumps = defaultdict(float), defaultdict(float), defaultdict(float)
    for (g, sub, p), x in gains.items():
        by_group[g] += x
        by_pass[p] += x
        jumps[(sub, p)] += x
    (sub, p), jump = max(jumps.items(), key=lambda kv: kv[1])
    lead = max(((g, x) for (g, s, q), x in gains.items() if (s, q) == (sub, p)), key=lambda gx: gx[1])
    back = defaultdict(float)
    back_cells = defaultdict(set)
    for cid, n, phase, closing, inc, found, kept, before, left, did in st['lim']:
        taken = min(found, before) - kept
        if cid in cons and taken > 1e-3:
            key = (phase // 10, 'biased' if phase % 10 == 2 else 'relax')
            back[key] += taken
            back_cells[key].add(cell_name(cons[cid].cell))
    return {
        'speed': norm(v), 'groups': dict(by_group), 'passes': dict(by_pass),
        'jump': (sub, p, jump, lead[0], lead[1]),
        'back': {k: (x, sorted(back_cells[k])) for k, x in back.items()},
        'rigid': sorted({cell_name(cons[c].cell) for c, g in groups.items() if g.startswith('rigid')}),
    }


def cell_name(cell):
    """A standing collider's chunk, or `el` for an unbroken element's collider."""
    return 'el' if cell is None else str(cell)


def describe(a):
    groups = ' '.join(f'{g} {x:+.1f}' for g, x in sorted(a['groups'].items(), key=lambda gx: -abs(gx[1]))
                      if abs(x) >= 0.05)
    passes = ' '.join(f'{p} {a["passes"].get(p, 0.0):+.1f}' for p in PASSES)
    sub, p, jump, lead, lead_x = a['jump']
    totals = {kind: sum(x for (_, q), (x, _) in a['back'].items() if q == kind) for kind in ('biased', 'relax')}
    back = f'biased {totals["biased"]:.0f}, relax {totals["relax"]:.0f} N·s'
    if a['back']:
        (s, q), (x, cells) = max(a['back'].items(), key=lambda kv: kv[1][0])
        back += f'; most in sub {s} {q}, {x:.0f} on cells {",".join(cells[:6])}{"..." if len(cells) > 6 else ""}'
    rigid = ','.join(a['rigid']) or '-'
    return (f'|v| {a["speed"]:.2f} | by group {groups} | by pass {passes} | largest gain sub {sub} {p} '
            f'{jump:+.1f} ({lead} {lead_x:+.1f}) | take-back {back} | rigid cells {rigid}')


def piece_line(arm, x, buried):
    st = arm.first_step(x)
    chunks = next(b['chunks'] for b in arm.run.births if b['birth'] == x['piece'])
    deep = sum(1 for c in chunks if (arm.house, c) in buried)
    head = (f"piece {x['piece']} +{x['t']:.3f}s {x['kg']:.0f}kg/{x['chunks']}ch ({deep} buried) V {x['V']:.2f} "
            f"e-speed {x['espeed']:.2f} = {x['espeed'] / (2 * x['V']):.2f} x 2V, "
            f"{'touched' if x['overlap'] is not None else 'untouched'}")
    if st is None or x['piece'] not in st['head']['first']:
        return head + ' | first step not traced'
    return head + ' | ' + describe(attribute(st, x['piece'], buried, arm.house))


def arms(runs):
    for arm in ARMS:
        for drive in DRIVES:
            if os.path.exists(os.path.join(runs, f'{drive}-{arm}.jsonl')):
                yield Arm(runs, drive, arm)


def cmd_table(runs, buried):
    print('arm drive | first block: s, kg, e-speed m/s, /2V | fastest untouched (by e-speed): kg, e-speed m/s, '
          'V m/s, /2V | highest untouched /2V | over 2V: touched, untouched | hull m/s at +0.25, +1 s | cells '
          'freed by 1 s (buried) | pieces holding a buried chunk: count, fastest e-speed m/s, its vertical speed m/s')
    for arm in arms(runs):
        xs = arm.pieces()
        pick, _ = first_block(arm.run)
        first = (f"+{pick['t']:.3f} {pick['kg']:.0f} {pick['espeed']:.2f} {pick['espeed'] / (2 * pick['V']):.2f}"
                 if pick else 'none')
        untouched = [x for x in xs if x['overlap'] is None]
        top = max(untouched, key=lambda x: x['espeed']) if untouched else None
        fast = (f"{top['kg']:.0f} {top['espeed']:.2f} {top['V']:.2f} {top['espeed'] / (2 * top['V']):.2f}"
                if top else 'none')
        ratio = max((x['espeed'] / (2 * x['V']) for x in untouched), default=float('nan'))
        fast += f' | {ratio:.2f}'
        over = [x for x in xs if x['espeed'] > 2 * x['V']]
        touched = sum(1 for x in over if x['overlap'] is not None)
        cells, deep = arm.freed(buried)
        births = {b['birth']: b for b in arm.run.births}
        deep_pieces = [x for x in xs if any((arm.house, c) in buried for c in births[x['piece']]['chunks'])]
        top_deep = max(deep_pieces, key=lambda x: x['espeed']) if deep_pieces else None
        deep_text = (f"{len(deep_pieces)}, {top_deep['espeed']:.2f} {top_deep['vy']:+.2f}" if top_deep else '0')
        print(f'{arm.name:18s} | {first} | {fast} | {touched} {len(over) - touched} | '
              f'{arm.hull(0.25):.2f} {arm.hull(1.0):.2f} | {cells} ({deep}) | {deep_text}')


def cmd_over(runs, buried):
    for arm in arms(runs):
        over = sorted((x for x in arm.pieces() if x['espeed'] > 2 * x['V']), key=lambda x: x['t'])
        print(f'== {arm.name}: {len(over)} pieces over 2V by {UNTIL} s')
        for x in over:
            print('  ' + piece_line(arm, x, buried))


def cmd_first(runs, buried):
    for arm in arms(runs):
        pick, _ = first_block(arm.run)
        print(f'== {arm.name}: ' + (piece_line(arm, pick, buried) if pick else 'no block freed'))


def cmd_chunk(runs, buried, chunk):
    """Each start's piece born from the structure holding `chunk`, the same reading, and its chunks."""
    for arm in arms(runs):
        born = [b for b in arm.run.births if b['parent'] == -1 and chunk in b['chunks']]
        x = launch(arm.run, born[0]) if born else None
        if x is None:
            print(f'== {arm.name}: chunk {chunk} never leaves the structure')
            continue
        r = arm.run.row(x['step'], x['piece'])
        ground = r[9].get('static')
        print(f"== {arm.name}: chunks {sorted(born[0]['chunks'])}, rising {x['vy']:+.2f} m/s, in the terrain "
              f"{ground[1] if ground else 0.0:.3f} m\n  " + piece_line(arm, x, buried))


if __name__ == '__main__':
    cmd, runs, census = sys.argv[1], sys.argv[2], sys.argv[3]
    if cmd == 'chunk':
        cmd_chunk(runs, buried_chunks(census), int(sys.argv[4]))
    else:
        {'table': cmd_table, 'over': cmd_over, 'first': cmd_first}[cmd](runs, buried_chunks(census))
