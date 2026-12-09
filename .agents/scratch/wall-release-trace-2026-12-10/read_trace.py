"""The wall-release trace's reader (the game's environment destruction model, game state only).

python3 read_trace.py case <trace jsonl> <probe jsonl> <tick> <piece> [presser]   one block's first step
python3 read_trace.py whatif <probe jsonl>...                                     the what-if table
python3 read_trace.py held <trace jsonl> <tick> <presser> [cells]   what its contacts on standing cells hold
python3 read_trace.py warmed <trace jsonl> <tick>             what-if (a): the points it warm-started

The trace's lines are `src/wall_release_trace.rs`'s (the instrument commit): per traced step a head
(`first`: the bodies in their first step; `start`: each traced body's velocities), one `con` line per
contact constraint ([body, kind, collider, chunk] of each side, normal from body 1 to body 2, first
tangent, friction coefficient, flags, and per point: feature ids, anchors, point, penetration,
separation and normal speed at the step's start, effective mass, warm-start normal impulse and
tangent impulse, soft coefficients, compliance, spring, limiter token), then per substep the phase
lines `ph` 0 (after the substep's forces and the bound's deal), 1 (after the warm start), 2 (after the
biased solve), 3 (after the relax), and once 4 (after restitution): each traced body's solver
velocities and limiter scratch, and per point [accumulated normal impulse, bound, at bound, limiter
state 2, friction impulse along the two tangents, separation, normal speed, two tangent speeds];
`lim`: every limiter call on a traced point [con, point, phase = 10 x substep + 2 biased or 3 relax,
closing, increment, found, kept, held before, work left, work done]; `work`: the bound's count on
standing cells by pressing body, and the bodies' velocities and energy after the step.

`case` reads one block's first step: the push direction u is the hull's velocity at the step's start,
level. Per phase: the block's, the hull's and the presser's (default the hull) velocity along u, the
block's spin about u x up, and per other body's kind the impulse the block's points hold, along u,
with the normal and friction sums and the friction cap (mu times normal). A point counts as rigid
when no bound and no limiter names it (lim -1, bound inf): the bound reads no cell there
(`breakage::bounded::cell`: a buried chunk or an unbreakable element). Then the block's velocity and
spin per phase, world. Then per contact and substep: what the warm start applied (the impulse held at
the substep's start), what the biased and the relax passes added, the impulse held at its end,
friction against its cap, separation and the points' least normal speed. Then the limiter's calls
on the block's points per pass: cut points, impulse refused (found - kept) and taken back (held -
kept, where positive).

`whatif` reads probe files named <drive>-<hz>-<what-if>.jsonl beside their trace: the target block
(the first block the bound freed; for face-0 the stock run's 118 kg second-generation block,
chunk set {3}), its launch reading (the wall-release probe's `launch`), the hull's speed, the breach
and the bound's work on standing cells.

`held` reads a release step: the normal impulse a pressing body's contacts on standing cells hold
at each substep's end, the impulse what-if (a) carries into the freed block's first step. `warmed`
prints what-if (a)'s count of the first-step points it matched to such a held point, and their sum.
"""
import json
import math
import os
import sys
from collections import defaultdict

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..',
                                'wall-release-probe-2026-12-10'))
from read_release import Run, launch, first_block, norm  # noqa: E402

KIND_ORDER = ('hull', 'run', 'piece', 'first', 'dyn', 'standing', 'static')


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def unit(a):
    n = math.sqrt(dot(a, a))
    return [x / n for x in a]


def load(path):
    steps = {}
    for line in open(path):
        d = json.loads(line)
        if d.get('start') is True:
            continue
        if 'first' in d:
            steps[d['step']] = {'head': d, 'cons': {}, 'ph': [], 'lim': [], 'end': None}
        elif 'con' in d:
            steps[d['step']]['cons'][d['con']] = d
        elif 'ph' in d:
            steps[d['step']]['ph'].append(d)
        elif 'lim' in d:
            steps[d['lim']]['lim'] = d['calls']
        elif 'work' in d:
            steps[d['work']]['end'] = d
    return steps


def step_at(steps, tick):
    return next(st for st in steps.values() if st['head']['tick'] == tick)


class Contact:
    """One contact constraint on the block: the other side, and per point the block's anchor."""

    def __init__(self, c, block):
        second = c['b'][4] == block
        self.c = c
        self.side = 1.0 if second else -1.0
        self.kind = c['b'][1] if second else c['b'][5]
        self.other = c['b'][0] if second else c['b'][4]
        self.cell = c['b'][3] if second else c['b'][7]
        self.n = c['n']
        self.t1 = c['t1']
        self.t2 = cross(self.t1, self.n)
        self.mu = c['mu']
        self.warm = sum(p[9] for p in c['pts'])
        self.anchors = [p[3] if second else p[2] for p in c['pts']]
        self.limited = [p[-1] != -1 for p in c['pts']]

    def label(self, point_rows):
        rigid = not any(self.limited) and all(q[1] is None for q in point_rows)
        return 'rigid' if (self.kind == 'standing' and rigid) else (
            'bounded' if self.kind == 'standing' else '-')

    def on_block(self, q):
        """The impulse a point holds on the block, world: normal and friction."""
        P, fx, fy = q[0], q[5], q[6]
        jn = [self.side * P * x for x in self.n]
        jf = [self.side * (fx * a + fy * b) for a, b in zip(self.t1, self.t2)]
        return jn, jf


def case(trace, probe, tick, block, presser=None):
    steps = load(trace)
    st = step_at(steps, tick)
    run = Run(probe)
    h = st['head']
    tank = h['tank']
    presser = tank if presser is None else presser
    start = {b[0]: b for b in h['start']}
    hv = start[tank][1]
    u = unit([hv[0], 0.0, hv[2]])
    axis = cross(u, [0.0, 1.0, 0.0])
    mass = {e[0]: e[2] for e in st['end']['end']}
    m = mass[block]
    birth = next(b for b in run.births if b['birth'] == block and b['tick'] == tick)
    cons = {cid: Contact(c, block) for cid, c in st['cons'].items() if block in (c['b'][0], c['b'][4])}
    first_rows = {cid: pts for cid, pts in st['ph'][0]['c'] if cid in cons}
    labels = {cid: con.label(first_rows[cid]) for cid, con in cons.items()}
    groups = defaultdict(list)
    for cid, con in cons.items():
        key = con.kind if con.kind != 'standing' else f'standing-{labels[cid]}'
        groups[key].append(cid)
    keys = sorted(groups, key=lambda k: (KIND_ORDER.index(k.split('-')[0]), k))
    out = []
    out.append(f'# {os.path.basename(trace)}: tick {tick}, block {block}, {m:.1f} kg, chunks {birth["chunks"]}, '
               f'its first step (born at rest after the release that ended the step before)')
    out.append(f'# push u = the hull\'s level velocity at the step\'s start {[round(x, 4) for x in u]}; '
               f'hull speed along u {dot(hv, u):.3f} m/s; dt {run.dt} s, 6 substeps')
    pv = start[presser][1]
    out.append(f'# presser {presser} ({mass.get(presser, float("nan")):.1f} kg): velocity at the step\'s start '
               f'{[round(x, 3) for x in pv]}, along u {dot(pv, u):.3f} m/s')
    out.append('# contacts on the block: ' + ', '.join(
        f'{k} {len(groups[k])} ({sum(len(cons[c].anchors) for c in groups[k])} points)' for k in keys))
    out.append('')
    out.append('## per phase (ph 0 forces+deal, 1 warm start, 2 biased solve, 3 relax, 4 restitution)')
    out.append('## block v.u, hull v.u, presser v.u (m/s); block spin about u x up (rad/s; negative: its top goes forward);')
    out.append('## per group: impulse held on the block along u N·s [normal sum N·s, friction sum N·s, cap N·s]')
    out.append('sub ph | block v.u | hull v.u | presser v.u | spin | ' + ' | '.join(keys))
    for ph in st['ph']:
        bv = next(b for b in ph['b'] if b[0] == block)
        hb = next((b for b in ph['b'] if b[0] == tank), None)
        cols = []
        for k in keys:
            ju = nsum = fsum = cap = 0.0
            for cid, pts in ph['c']:
                if cid not in groups[k] or cid not in cons:
                    continue
                con = cons[cid]
                for q in pts:
                    jn, jf = con.on_block(q)
                    ju += dot(jn, u) + dot(jf, u)
                    nsum += q[0]
                    fsum += math.hypot(q[5], q[6])
                    cap += con.mu * q[0]
            cols.append(f'{ju:+8.0f} [{nsum:7.0f} {fsum:7.0f} {cap:7.0f}]')
        pb = next((b for b in ph['b'] if b[0] == presser), None)
        hu = dot(hb[1], u) if hb else float('nan')
        pu = dot(pb[1], u) if pb else float('nan')
        out.append(f'{ph["sub"]} {ph["ph"]} | {dot(bv[1], u):7.3f} | {hu:6.3f} | {pu:6.3f} | {dot(bv[2], axis):+6.2f} | '
                   + ' | '.join(cols))
    end = next(e for e in st['end']['end'] if e[0] == block)
    out.append(f'end: block v {[round(x, 3) for x in end[3]]} w {[round(x, 3) for x in end[4]]} KE {end[5]:.0f} J; '
               f'e-speed {math.sqrt(2 * end[5] / m):.2f} m/s')
    out.append('')
    out.append('## the block\'s velocity (m/s) and spin (rad/s) per phase, world')
    for ph in st['ph']:
        bv = next(b for b in ph['b'] if b[0] == block)
        out.append(f'{ph["sub"]} {ph["ph"]} | v {[round(x, 3) for x in bv[1]]} | w {[round(x, 3) for x in bv[2]]}')
    out.append('')
    out.append('## per phase, change of the block\'s v.u by group (m/s): warm start (0->1), biased (1->2), relax (2->3)')
    phases = {(ph['sub'], ph['ph']): ph for ph in st['ph']}

    def held_u(ph, k):
        total = 0.0
        for cid, pts in ph['c']:
            if cid in groups[k]:
                con = cons[cid]
                for q in pts:
                    jn, jf = con.on_block(q)
                    total += dot(jn, u) + dot(jf, u)
        return total

    sums = defaultdict(float)
    out.append('sub | ' + ' | '.join(f'{k}: warm biased relax' for k in keys))
    for sub in range(1, 7):
        cols = []
        for k in keys:
            w = held_u(phases[(sub, 0)], k) / m
            b = (held_u(phases[(sub, 2)], k) - held_u(phases[(sub, 1)], k)) / m
            r = (held_u(phases[(sub, 3)], k) - held_u(phases[(sub, 2)], k)) / m
            sums[(k, 'w')] += w
            sums[(k, 'b')] += b
            sums[(k, 'r')] += r
            cols.append(f'{w:+6.2f} {b:+6.2f} {r:+6.2f}')
        out.append(f'{sub} | ' + ' | '.join(cols))
    out.append('sum | ' + ' | '.join(f'{sums[(k, "w")]:+6.2f} {sums[(k, "b")]:+6.2f} {sums[(k, "r")]:+6.2f}' for k in keys))
    out.append('')
    out.append('## spin about u x up held on the block by group (N·m·s), at each substep\'s end')
    out.append('sub | ' + ' | '.join(keys))
    for sub in range(1, 7):
        ph = phases[(sub, 3)]
        cols = []
        for k in keys:
            total = 0.0
            for cid, pts in ph['c']:
                if cid in groups[k]:
                    con = cons[cid]
                    for q, r in zip(pts, con.anchors):
                        jn, jf = con.on_block(q)
                        total += dot(cross(r, [a + b for a, b in zip(jn, jf)]), axis)
            cols.append(f'{total:+8.0f}')
        out.append(f'{sub} | ' + ' | '.join(cols))
    out.append('')
    out.append('## the bound\'s limiter on the block\'s points, per pass: calls, points cut, impulse refused '
               '(found - kept) and taken back (held - kept, where kept < held), N·s; least work left, J')
    lim = defaultdict(lambda: [0, 0, 0.0, 0.0, float('inf')])
    for cid, n, phase, closing, inc, found, kept, held, left, did in st['lim']:
        if cid not in cons:
            continue
        a = lim[phase]
        a[0] += 1
        if kept < found - 1e-3:
            a[1] += 1
            a[2] += found - kept
        a[3] += max(0.0, held - kept)
        a[4] = min(a[4], left)
    for phase in sorted(lim):
        a = lim[phase]
        out.append(f'substep {phase // 10} {"biased" if phase % 10 == 2 else "relax "} | {a[0]} calls, {a[1]} cut | '
                   f'refused {a[2]:.0f} | taken back {a[3]:.0f} | least left {a[4]:.0f}')
    out.append('')
    out.append('## the presser\'s traced contacts on others than the block: other (kind entity cell), normal into the '
               'presser (along u, up); normal impulse held at each substep\'s end, N·s')
    for cid, c in sorted(st['cons'].items()):
        if presser not in (c['b'][0], c['b'][4]) or block in (c['b'][0], c['b'][4]):
            continue
        con = Contact(c, presser)
        n_into = [con.side * x for x in con.n]
        rows = [sum(q[0] for i, pts in phases[(sub, 3)]['c'] if i == cid for q in pts) for sub in range(1, 7)]
        out.append(f'con {cid}: {con.kind} {con.other} cell {con.cell} n.u {dot(n_into, u):+.2f} n.up {n_into[1]:+.2f} | '
                   + ' '.join(f'{r:.0f}' for r in rows))
    out.append('')
    out.append('## work the bound counted on standing cells over the step, J, by pressing body')
    out.append(' '.join(f'{b}:{w:.0f}' for b, w in st['end']['by'] if w > 0.5))
    out.append('')
    out.append('## per contact and substep: id, other (kind entity cell), standing law, cold or warm at the step\'s start, normal into the '
               'block (along u, up), points')
    out.append('##   sub: warm (held at the start), +biased, +relax, = held at the end (normal N·s, sum over points); '
               'friction | cap at the end; least separation m; least normal speed m/s (negative closes)')
    for cid in sorted(cons, key=lambda c: (keys.index(next(k for k in keys if c in groups[k])), c)):
        con = cons[cid]
        n_into = [con.side * x for x in con.n]
        out.append(f'con {cid}: {con.kind} {con.other} cell {con.cell} {labels[cid]} '
                   f'{"cold" if con.warm == 0 else f"warm {con.warm:.0f}"} '
                   f'n.u {dot(n_into, u):+.2f} n.up {n_into[1]:+.2f}, {len(con.anchors)} points, mu {con.mu:.2f}')
        for sub in range(1, 7):
            rows = {p: next(pts for i, pts in phases[(sub, p)]['c'] if i == cid) for p in (0, 1, 2, 3)}
            held = [sum(q[0] for q in rows[p]) for p in (0, 1, 2, 3)]
            fr = sum(math.hypot(q[5], q[6]) for q in rows[3])
            sep = min(q[7] for q in rows[3])
            vn = min(q[8] for q in rows[3])
            out.append(f'   {sub}: {held[0]:8.0f} {held[2] - held[1]:+8.0f} {held[3] - held[2]:+8.0f} = {held[3]:8.0f}; '
                       f'{fr:7.0f} | {con.mu * held[3]:7.0f}; {sep:+.4f}; {vn:+.2f}')
    print('\n'.join(out))


def hull_speed(run, tick):
    s = next((s for s in run.steps.values() if s['tick'] == tick), None)
    return norm(s['tank'][1]) if s and s['tank'] else float('nan')


def whatif(paths):
    print('run | target block: born s after the first touch, kg, e-speed/2V, v along the hull m/s, contact energy made '
          'by the hull, pieces and standing cells kJ | hull m/s: before, after its first step, at +0.25, +0.5, +1 s | '
          'cells freed by 0.25, 0.5, 1, 5 s | bound work on standing kJ: its first step, by the block / all; '
          'the first 0.3 s, all | bound-freed pieces of the first 1 s born moving / at rest')
    target_chunks = {}
    for path in paths:
        run = Run(path)
        name = run.name
        drive, hz, what = name.rsplit('-', 2)
        trace = path.removesuffix('.jsonl') + '-trace.jsonl'
        steps = load(trace)
        if drive.startswith('face-0'):
            key = (drive, hz)
            if what == 'stock':
                xs = [x for x in (launch(run, b) for b in run.bound_births() if run.t(b['step']) <= 1.0) if x]
                over = [x for x in xs if x['espeed'] > 2 * x['V'] and x['overlap'] is None]
                top = max(over, key=lambda x: x['espeed'])
                target_chunks[key] = next(b['chunks'] for b in run.births if b['birth'] == top['piece'])
            births = [b for b in run.births if b['chunks'] == target_chunks[(drive, hz)]]
            x = launch(run, births[0]) if births else None
        else:
            x, _ = first_block(run)
        t0 = run.first
        speeds = []
        for after in (0.25, 0.5, 1.0):
            s = run.steps.get(t0 + int(round(after / run.dt)))
            speeds.append(norm(s['tank'][1]) if s and s['tank'] else float('nan'))
        freed = []
        for limit in (0.25, 0.5, 1.0, 5.0):
            freed.append(sum(len(c) for step, c in run.freed.items() if 0 < run.t(step) <= limit + 1e-9))
        if x is None:
            head = 'not freed'
            before = after_step = float('nan')
            first_work = '-'
        else:
            made = x['made']
            head = (f"+{x['t']:.3f} {x['kg']:.0f} {x['espeed'] / (2 * x['V']):.2f} {x['along']:+.2f} "
                    f"{made['hull'] / 1e3:+.1f} {made['piece'] / 1e3:+.1f} {made['standing'] / 1e3:+.1f}")
            tick = run.steps[x['step']]['tick']
            before = hull_speed(run, tick - 1)
            after_step = hull_speed(run, tick)
            st = next((s for s in steps.values() if s['head']['tick'] == tick), None)
            if st:
                by = dict((b, w) for b, w in st['end']['by'])
                first_work = f"{by.get(x['piece'], 0.0) / 1e3:.1f}/{sum(by.values()) / 1e3:.1f}"
            else:
                first_work = '-'
        window = sum(w for s in steps.values() for _, w in s['end']['by']) / 1e3
        early = [b for b in run.bound_births() if run.t(b['step']) <= 1.0]
        moving = sum(1 for b in early if norm(b['v']) > 0.0)
        print(f'{name:24s} | {head} | {before:.2f} {after_step:.2f} {speeds[0]:.2f} {speeds[1]:.2f} {speeds[2]:.2f} | '
              f'{freed[0]} {freed[1]} {freed[2]} {freed[3]} | {first_work}; {window:.1f} | {moving}/{len(early) - moving}')


def held(trace, tick, presser, cells=None):
    st = step_at(load(trace), tick)

    def on_cell(c, standing):
        return c['b'][standing + 1] == 'standing' and (cells is None or c['b'][standing + 3] in cells)

    cons = {cid: c for cid, c in st['cons'].items()
            if (c['b'][0] == presser and on_cell(c, 4)) or (c['b'][4] == presser and on_cell(c, 0))}
    rows = []
    for ph in st['ph']:
        if ph['ph'] == 3:
            rows.append(sum(q[0] for cid, pts in ph['c'] if cid in cons for q in pts))
    work = dict((b, w) for b, w in st['end']['by']).get(presser, 0.0)
    where = 'standing cells' if cells is None else f'cells {sorted(cells)}'
    print(f'{os.path.basename(trace)} tick {tick}: body {presser}, {len(cons)} contacts on {where} '
          f'({sum(len(c["pts"]) for c in cons.values())} points); normal impulse held at each substep\'s end, N·s: '
          + ' '.join(f'{r:.0f}' for r in rows) + f'; work the bound counted for it {work:.0f} J')


def warmed(trace, tick):
    for line in open(trace):
        d = json.loads(line)
        if d.get('warmed') == tick:
            print(f'{os.path.basename(trace)} tick {tick}: {d["points"]} first-step points matched, '
                  f'normal impulse carried {d["normal"]:.0f} N·s')


if __name__ == '__main__':
    if sys.argv[1] == 'held':
        held(sys.argv[2], int(sys.argv[3]), int(sys.argv[4]),
             {int(c) for c in sys.argv[5].split(',')} if len(sys.argv) > 5 else None)
    elif sys.argv[1] == 'warmed':
        warmed(sys.argv[2], int(sys.argv[3]))
    elif sys.argv[1] == 'case':
        case(sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5]),
             int(sys.argv[6]) if len(sys.argv) > 6 else None)
    elif sys.argv[1] == 'whatif':
        whatif(sys.argv[2:])
