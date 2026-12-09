"""The wall-ram spring probe's reader (the game's destruction model, game state only).

python3 read_wall.py <probe jsonl>... [--steps] [--first] [--rise] [--peak]
python3 read_wall.py <probe jsonl>... --table | --peaks
python3 read_wall.py <probe jsonl> --csv <out.csv.gz>

A run's window is 0.5 s before the first touch to 3 s after it (16 and 96 steps at 32 Hz). Along
the push is along the tank's level heading the step before it touched.
--table   one line per run: the tank's speed at the touch, the first crossing, the fastest chunk, the
          fastest rise, the fastest centre of mass along the level, the tank's own rise and turn rate
          in the first 8 steps, the debris' peak kinetic energy against the tank's lost kinetic
          energy then, the tank's deepest overlap on a standing cell or a piece, and the energy each
          kind of contact gave pairs, summed where positive per piece and step.
--steps   per step: the tank's speed and rise, its deepest overlap on a standing cell and on a
          piece, the fastest chunk, the fastest rise, the debris' kinetic energy, the tank's lost
          kinetic energy, the energy contacts gave pairs by kind, and the pieces born and chunks freed.
--first   the first piece whose fastest chunk outran the tank or rose faster than 1 m/s: every
          contact on it in its last steps, summed by the other body's kind.
--rise, --peak  the fastest-rising piece, or the piece of the fastest chunk, from its birth.
--peaks   the fastest chunk and rise, each with the step its piece gained most of it in.
--csv     the window's rows: the tank, then every awake piece, with its contacts by kind.

A piece row is [entity, kg, centre of mass, v, w, KE J, fastest chunk m/s, fastest chunk rise m/s,
external acceleration m/s², {kind: [points, deepest overlap m, impulse on it N·s, work on it J,
energy given the pair J]}]. Kinds: hull and run (the tank's hull and track runs), piece, standing
(a cell of a standing construction), static (the terrain). The energy given the pair is the
impulse times the mean relative velocity at the point over the step: a contact that only stops or
pushes keeps it at or under zero. A piece-piece contact is in both pieces' rows, so its pair energy
is halved in sums over pieces."""
import json
import re
import sys

BEFORE, AFTER = 16, 96
KINDS = ('hull', 'run', 'static', 'standing', 'piece')


def load(path):
    steps, births, traces, done = [], [], [], None
    for line in open(path):
        line = re.sub(r'(?<=[:,\[])(-?)inf(?=[,\]}])', lambda m: m.group(1) + 'Infinity', line)
        d = json.loads(line)
        if 'tank' in d:
            steps.append(d)
        elif 'birth' in d:
            births.append(d)
        elif 'trace' in d:
            traces.append(d)
        elif 'done' in d:
            done = d
    return steps, births, traces, done


def norm(v):
    return sum(x * x for x in v) ** 0.5


def tank_speed(s):
    return norm(s['tank'][1])


class Run:
    def __init__(self, path):
        self.path = path
        self.steps, self.births, self.traces, done = load(path)
        self.first = done['first_touch']
        by_step = {s['step']: s for s in self.steps}
        self.before = by_step[self.first - 1]
        self.v_touch = tank_speed(self.before)
        v = self.before['tank'][1]
        flat = (v[0] ** 2 + v[2] ** 2) ** 0.5
        # The push: the tank's level heading the step before it touched.
        self.heading = (v[0] / flat, 0.0, v[2] / flat)
        self.window = [s for s in self.steps if -BEFORE <= s['step'] - self.first <= AFTER]

    def rel(self, step):
        return step - self.first

    def birth(self, piece, step):
        """The piece's birth line at or before `step` (absolute): Bevy reuses entity indices."""
        return max((b for b in self.births if b['birth'] == piece and b['step'] <= step),
                   key=lambda b: b['step'], default=None)

    def born(self, piece, step):
        b = self.birth(piece, step)
        return self.rel(b['step']) if b else None

    def peak(self, col):
        best = (0.0, None, None, None)
        for s in self.window:
            for r in s['p']:
                if r[col] > best[0]:
                    best = (r[col], self.rel(s['step']), r, tank_speed(s))
        return best

    def peak_horizontal(self):
        best = (0.0, None, None)
        for s in self.window:
            for r in s['p']:
                h = (r[3][0] ** 2 + r[3][2] ** 2) ** 0.5
                if h > best[0]:
                    best = (h, self.rel(s['step']), r)
        return best

    def pair_energy(self, s):
        out = dict.fromkeys(KINDS, 0.0)
        for r in s['p']:
            for kind, k in r[9].items():
                out[kind] = out.get(kind, 0.0) + (k[4] / 2 if kind == 'piece' else k[4])
        return out

    def windowed_pair_energy(self, start=0):
        out = dict.fromkeys(KINDS, 0.0)
        for s in self.window:
            if self.rel(s['step']) >= start:
                for kind, e in self.pair_energy(s).items():
                    out[kind] = out.get(kind, 0.0) + e
        return out

    def given(self):
        """The energy contacts gave pairs over the window, by kind: each piece's step sum of a
        kind counted where it is positive."""
        out = dict.fromkeys(KINDS, 0.0)
        for s in self.window:
            if self.rel(s['step']) >= 0:
                for r in s['p']:
                    for kind, k in r[9].items():
                        if k[4] > 0:
                            out[kind] += k[4] / 2 if kind == 'piece' else k[4]
        return out

    def kick(self):
        """The tank's largest rise speed (m/s) and turn rate (rad/s) in the first 8 steps after the
        first touch, and the step of the rise."""
        rise = max(((s['tank'][1][1], self.rel(s['step'])) for s in self.window
                    if 0 <= self.rel(s['step']) <= 8), default=(0.0, None))
        turn = max((norm(s['tank'][2]) for s in self.window if 0 <= self.rel(s['step']) <= 8), default=0.0)
        return rise[0], rise[1], turn

    def ke_peak(self):
        ke0 = self.before['tank'][3]
        best = max((s for s in self.window if self.rel(s['step']) >= 0), key=lambda s: s['ke'])
        return best['ke'], self.rel(best['step']), ke0 - best['tank'][3]

    def first_crossing(self):
        traced = {}
        for t in self.traces:
            traced.setdefault((t['trace'], t['at']), []).append(t)
        if not traced:
            return None
        (piece, at), lines = min(traced.items(), key=lambda kv: (kv[0][1], -kv[1][-1]['fastest']))
        return piece, lines


def kinds_of(contacts, step, birth_step):
    """Contacts summed by kind: points, deepest overlap, impulse, work on the piece, energy given
    the pair, summed warm start, and the points new this step, moved with a collider from an
    earlier body, or carried from an earlier step of the same body."""
    out = {}
    for c in contacts:
        k = out.setdefault(c['kind'], {'n': 0, 'pen': -1.0, 'J': [0.0, 0.0, 0.0], 'W': 0.0,
                                       'Wp': 0.0, 'warm': 0.0, 'new': 0, 'moved': 0, 'carried': 0})
        k['n'] += 1
        k['pen'] = max(k['pen'], c['pen'])
        k['J'] = [a + b for a, b in zip(k['J'], c['J'])]
        k['W'] += c['work']
        k['Wp'] += c['pair_work']
        k['warm'] += abs(c['warm'])
        if c['pair_first'] == step:
            k['new'] += 1
        elif birth_step == step:
            k['moved'] += 1
        else:
            k['carried'] += 1
    return out


def split(run, v):
    """A velocity's part along the push and its rise, m/s."""
    return sum(a * b for a, b in zip(v, run.heading)), v[1]


def show_first(run):
    found = run.first_crossing()
    if not found:
        print('  no piece crossed')
        return
    piece, lines = found
    t = lines[-1]
    b = run.birth(piece, t['step'])
    row = next(r for s in run.steps if s['step'] == t['step'] for r in s['p'] if r[0] == piece)
    mass = row[1]
    push, rise = split(run, t['v1'])
    print(f'  first crossing +{run.rel(t["at"])}: piece {piece}, {len(b["chunks"])} chunks, {mass:.0f} kg, born '
          f'+{run.rel(b["step"])} ({"from the structure" if b["parent"] == -1 else "split from " + str(b["parent"])}, '
          f'spawn v {b["v"]}); fastest chunk {t["fastest"]:.2f}, rising {t["rising"]:.2f}, tank {t["tank_speed"]:.2f} '
          f'm/s; centre of mass {push:+.2f} along the push, {rise:+.2f} up, spin {norm(t["w1"]):.1f} rad/s')
    for t in lines:
        print(f'    +{run.rel(t["step"])}: v0 {t["v0"]} -> v1 {t["v1"]}, KE {t["ke0"]:.0f} -> {t["ke1"]:.0f} J; '
              f'between {t["between"]} aext {t["aext"]} residual {t["residual"]}')
        for kind, k in sorted(kinds_of(t['contacts'], t['step'], b['step']).items()):
            dv = [x / mass for x in k['J']]
            p, u = split(run, dv)
            print(f'      {kind:8s} {k["n"]:3d} pts  deepest {k["pen"]:+.3f} m  dv {p:+7.2f} along, {u:+7.2f} up '
                  f'm/s  work {k["W"]:+9.0f} J  pair {k["Wp"]:+9.0f} J  warm {k["warm"]:.0f}  '
                  f'new/moved/carried {k["new"]}/{k["moved"]}/{k["carried"]}')


def show_history(run, col, label):
    value, at, row, _ = run.peak(col)
    if row is None:
        return
    piece = row[0]
    at_step = at + run.first
    b = run.birth(piece, at_step)
    print(f'  {label} {value:.2f} m/s at +{at}: piece {piece}, {len(b["chunks"])} chunks, {row[1]:.0f} kg, born '
          f'+{run.rel(b["step"])} ({"from the structure" if b["parent"] == -1 else "split from " + str(b["parent"])})')
    for s in run.window:
        if not b['step'] <= s['step'] <= at_step + 1:
            continue
        r = next((r for r in s['p'] if r[0] == piece), None)
        if r is None:
            continue
        push, rise = split(run, r[3])
        gains = ' '.join(f'{kind}: {k[0]} pts, deepest {k[1]:.2f}, dv {split(run, [j / r[1] for j in k[2]])[0]:+.2f} '
                         f'along {k[2][1] / r[1]:+.2f} up, pair {k[4]:+.0f} J;'
                         for kind, k in sorted(r[9].items()))
        print(f'    +{run.rel(s["step"])}: tank {tank_speed(s):.2f} | {push:+.2f} along {rise:+.2f} up, spin '
              f'{norm(r[4]):.1f}, fastest {r[6]:.2f} rise {r[7]:.2f} | {gains}')


def peaks(run, name):
    """The fastest chunk and the fastest rise, each with the step its piece gained most of it in
    and that step's contacts by kind (points, deepest overlap, dv along the push and up, pair
    energy). A gain near nothing means the speed was inherited or fallen into."""
    out = []
    for col, label in ((6, 'fastest'), (7, 'rise')):
        value, at, row, speed = run.peak(col)
        piece = row[0]
        b = run.birth(piece, at + run.first)
        rows = [(run.rel(s['step']), r, tank_speed(s)) for s in run.window
                if b['step'] <= s['step'] <= at + run.first for r in s['p'] if r[0] == piece]
        gain = (rows[0][1][col], rows[0][0], rows[0][1], rows[0][2])
        for (_, before, _), (rel, r, speed_then) in zip(rows, rows[1:]):
            if r[col] - before[col] > gain[0]:
                gain = (r[col] - before[col], rel, r, speed_then)
        g, rel, r, speed_then = gain
        kinds = ' '.join(f'{k} {v[0]} pts {v[1]:.2f} m dv {split(run, [j / r[1] for j in v[2]])[0]:+.1f}/'
                         f'{v[2][1] / r[1]:+.1f} pair {v[4]:+.0f} J;' for k, v in sorted(r[9].items()))
        out.append(f'{name:12s} {label:7s} {value:5.2f} at +{at:<3d} (tank {speed:.2f}) piece {piece} '
                   f'{row[1]:.0f} kg born +{run.rel(b["step"])} {"from the structure" if b["parent"] == -1 else "in a split"}'
                   f' | most gained, {g:+.2f} m/s, at +{rel} (tank {speed_then:.2f}): {kinds}')
    return out


def write_csv(run, out):
    """Every step of the window: the tank, then every piece whose fastest chunk moves at 0.5 m/s or
    more (a piece at rest on its pile is left out), with its velocity, spin, kinetic energy, fastest
    chunk, fastest rise, and its contacts by kind."""
    import gzip
    with gzip.open(out, 'wt') as f:
        f.write('step,body,kg,vx,vy,vz,wx,wy,wz,ke_J,fastest_chunk_m_s,fastest_rise_m_s,'
                + ','.join(f'{k}_points,{k}_deepest_m,{k}_dv_along,{k}_dv_up,{k}_pair_J' for k in KINDS) + '\n')
        for s in run.window:
            rel = run.rel(s['step'])
            t = s['tank']
            f.write(f'{rel},tank,,' + ','.join(f'{x:.3f}' for x in t[1] + t[2]) + f',{t[3]:.0f},,'
                    + ',' * (5 * len(KINDS) - 1) + '\n')
            for r in s['p']:
                if r[6] < 0.5:
                    continue
                cols = []
                for k in KINDS:
                    if k in r[9]:
                        kk = r[9][k]
                        along, up = split(run, [j / r[1] for j in kk[2]])
                        cols += [kk[0], f'{kk[1]:.3f}', f'{along:.2f}', f'{up:.2f}', f'{kk[4]:.0f}']
                    else:
                        cols += [''] * 5
                f.write(f'{rel},{r[0]},{r[1]:.0f},' + ','.join(f'{x:.3f}' for x in r[3] + r[4])
                        + f',{r[5]:.0f},{r[6]:.2f},{r[7]:.2f},' + ','.join(str(c) for c in cols) + '\n')


def show_steps(run):
    births = {}
    for b in run.births:
        births.setdefault(run.rel(b['step']), []).append(b)
    print('  step  tank m/s, rise m/s  overlap on standing/piece m  fastest  rise  debris KE J  tank KE lost J'
          '  pair energy by kind J (hull run static standing piece)  pieces born (structure/split), chunks freed')
    ke0 = run.before['tank'][3]
    for s in run.window:
        rel = run.rel(s['step'])
        fastest = max((r[6] for r in s['p']), default=0.0)
        rise = max((r[7] for r in s['p']), default=0.0)
        pair = run.pair_energy(s)
        here = births.get(rel, [])
        freed = sum(len(b['chunks']) for b in here if b['parent'] == -1)
        print(f'  {rel:+4d} {tank_speed(s):5.2f} {s["tank"][1][1]:+5.2f}  {s["hull_pen"][0]:6.3f} '
              f'{s["hull_pen"][1]:6.3f}  {fastest:7.2f} {rise:6.2f} {s["ke"]:10.0f} {ke0 - s["tank"][3]:12.0f}  '
              + ' '.join(f'{pair.get(k, 0.0):+8.0f}' for k in KINDS)
              + f'  {sum(b["parent"] == -1 for b in here)}/{sum(b["parent"] != -1 for b in here)}, {freed}')


def table_line(run, name):
    fastest = run.peak(6)
    rise = run.peak(7)
    horizontal = run.peak_horizontal()
    ke, ke_at, lost = run.ke_peak()
    given = run.given()
    pen = max(max(s['hull_pen']) for s in run.window)
    kick = run.kick()
    found = run.first_crossing()
    cross = '-'
    if found:
        piece, lines = found
        t = lines[-1]
        cross = (f'+{run.rel(t["at"])} {t["fastest"]:.2f}/{t["rising"]:.2f} at tank {t["tank_speed"]:.2f}')
    return (f'{name:16s} touch {run.v_touch:.2f} | first {cross} | fastest {fastest[0]:.2f} at +{fastest[1]} '
            f'(tank {fastest[3]:.2f}) | rise {rise[0]:.2f} at +{rise[1]} | horiz {horizontal[0]:.2f} at '
            f'+{horizontal[1]} | tank rise {kick[0]:+.2f} at +{kick[1]}, turn {kick[2]:.2f} | KE {ke:.0f} at '
            f'+{ke_at} vs lost {lost:.0f} | hull overlap {pen:.3f} | given '
            + ' '.join(f'{k}{given.get(k, 0.0):+.0f}' for k in KINDS))


if __name__ == '__main__':
    paths = [a for a in sys.argv[1:] if not a.startswith('--') and not a.endswith('.csv.gz')]
    for path in paths:
        run = Run(path)
        name = path.rsplit('/', 1)[-1].removesuffix('.jsonl')
        if '--table' in sys.argv:
            print(table_line(run, name))
            continue
        if '--peaks' in sys.argv:
            print('\n'.join(peaks(run, name)))
            continue
        if '--csv' in sys.argv:
            write_csv(run, sys.argv[sys.argv.index('--csv') + 1])
            continue
        print(f'== {name}: first touch at step {run.first}, tank {run.v_touch:.2f} m/s')
        print(' ', table_line(run, name))
        if '--steps' in sys.argv:
            show_steps(run)
        if '--first' in sys.argv:
            show_first(run)
        if '--rise' in sys.argv:
            show_history(run, 7, 'fastest rise')
        if '--peak' in sys.argv:
            show_history(run, 6, 'fastest chunk')
