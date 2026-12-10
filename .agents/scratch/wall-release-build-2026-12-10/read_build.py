"""The wall-release build's probe reader (the game's environment destruction model, game state only).

python3 read_build.py <runs dir> [<census dir>]

Reads every start `<arm>-<bake>-<drive>.jsonl` the probe wrote (`run_wall.sh`) with its server log,
and the build's censuses `census-build-<bake>.jsonl` (`run_census.sh`). Prints one line a start,
then per arm, bake and pose the medians of the design's readings and its kill lines.

A piece row is [entity, kg, centre of mass, v, w, KE J, fastest chunk m/s, fastest chunk rise m/s,
external acceleration m/s², {kind: [points, deepest overlap m, impulse N·s, work J, pair energy J]},
pusher's speed at the step's start and at its end, m/s, or nulls]. Kinds: hull and run (the
tank's), piece, standing, static (the terrain). A piece's first step is the physics step after
its release from standing matter, the step its birth line names (parent -1: a child of a moving
piece's split carries its parent's motion and is no release); its hull step the first step a
hull or run point holds it. V, its reference speed at a step, is the greater of its pusher's
speeds at the step's start and end (a pusher released at rest the step before carries the
hull's push through the step from no speed), or the hull's where nothing moving presses it; it
is over when its fastest chunk passes 2V + g dt, g dt the speed a step of gravity adds. The line
as the design writes it, the pusher's speed at the step's start and 2V alone, is counted beside.
Both are section 6's readings; kill line 1 is the restated one below.

Kill lines (the design's section 6, line 1 as restated; on the build):
1. in a piece's judged step, its release at rest or its hull step: carried when its energy speed
   sqrt(2 KE / m), spin included, already passed 2V + g dt at the step's start, which is reported
   and not judged; else it fails if its energy speed passes 2V + g dt at the step's end, or if its
   contacts in the step give it and the bodies it touches net energy (the pair energy summed over
   every kind) past the reading's rounding, half a hundredth of a joule for each kind summed (the
   probe writes each to 0.01 J). Its speed at the step's start: none for a release, its row the
   step before, none when it had none (asleep), or for a split's child born that step the speed
   its birth line gives it, its parent's motion at its centre, spin left out;
2. the hull at +0.25 s under half stock's median for the pose and bake;
3. a piece's first-step overlap on the terrain past tau + ds * L / 4: tau the ground line, ds its
   construction's greatest change of slope (census), L the greatest diameter of its chunks' hulls
   (census; a hull's diameter is at least its longest edge, so the line is drawn wide);
4. a panic, or a freed cell no piece holds within two steps.
"""
import glob
import json
import math
import os
import re
import statistics
import sys

TAU = 0.02  # the ground line, m: avian_ext::narrow_phase::touching_distance (READ)
G = 9.81  # gravity, m/s^2: Avian's default `Gravity`, which the server keeps (READ)


def norm(v):
    return sum(x * x for x in v) ** 0.5


def over(fastest, speed):
    """The fastest chunk over twice a speed; a pusher at rest at the step's start gives infinity."""
    return fastest / (2 * speed) if speed > 0 else math.inf


def median(xs):
    return statistics.median(xs) if xs else None


class Start:
    def __init__(self, path):
        self.path = path
        name = os.path.basename(path)[: -len('.jsonl')]
        self.arm, self.bake, self.drive = name.split('-', 2)
        self.pose = self.drive.split('-')[0]
        self.steps, self.births, self.freed = {}, [], []
        self.done = None
        for line in open(path):
            line = re.sub(r'(?<=[:,\[])(-?)inf(?=[,\]}])', lambda m: m.group(1) + 'Infinity', line)
            d = json.loads(line)
            if 'tank' in d:
                self.steps[d['step']] = d
            elif 'birth' in d:
                self.births.append(d)
            elif 'freed' in d:
                self.freed.append(d)
            elif 'done' in d:
                self.done = d
            elif 'start' in d:
                self.dt = d['dt']
        self.first = self.done['first_touch'] if self.done else None
        self.read_log(path[: -len('.jsonl')] + '-server.log')

    def read_log(self, log):
        self.panics = 0
        self.law_us = []
        self.tick_us = []
        for line in open(log, errors='replace'):
            if 'panicked' in line:
                self.panics += 1
            if line.startswith('server_stats '):
                d = json.loads(line.split(' ', 1)[1])
                if d['construction']['departed_chunks'] > 0 and d['ticks'] > 0:
                    law = sum(d[k]['total'] for k in ('structure_us', 'bound_us', 'release_us')
                              if d[k] is not None)
                    self.law_us.append((law, d['ticks']))
                    self.tick_us.append((d['tick_us']['total'], d['ticks']))

    def hull_speed(self, step):
        s = self.steps.get(step)
        return norm(s['tank'][1]) if s and s['tank'] else None

    def at(self, seconds):
        return self.hull_speed(self.first + round(seconds / self.dt))

    def rows(self, birth):
        """The piece's rows from its birth to the next birth of its entity index."""
        later = [b['step'] for b in self.births if b['birth'] == birth['birth'] and b['step'] > birth['step']]
        end = min(later) if later else float('inf')
        out = []
        for step in sorted(self.steps):
            if birth['step'] <= step < end:
                for r in self.steps[step]['p']:
                    if r[0] == birth['birth']:
                        out.append((step, r))
        return out

    def energy_speed(self, row):
        return math.sqrt(2 * row[5] / row[1])

    def before(self, birth, rows, step):
        """A piece's energy speed at its step's start (kill line 1's carried test)."""
        if step == birth['step']:
            return 0.0 if birth['parent'] == -1 else norm(birth['v'])
        prior = next((r for s, r in rows if s == step - 1), None)
        return self.energy_speed(prior) if prior else 0.0

    def reference(self, step, row):
        """V at the step, and V as the design writes it: the pusher's speeds, or the hull's."""
        if row[10] is None:
            return self.hull_speed(step), self.hull_speed(step)
        return max(row[10], row[11]), row[10]

    def read(self, census):
        g_dt = G * self.dt
        # (fastest over 2V + g dt, fastest over 2V, piece kg, step after touch, by pusher or hull)
        self.first_step = []
        self.judged = []  # kill line 1's judged steps, carried ones included
        self.unjudged = 0  # first or hull steps with neither a pusher nor a hull row: none expected
        self.later = []  # (fastest over 2 x pusher + g dt, over 2 x pusher), past those steps
        self.terrain, self.hull_pen = [], []
        self.ground_breaches = []  # (overlap, limit, chunks)
        for b in self.births:
            rows = self.rows(b)
            if not rows:
                continue
            judged = set()
            first = rows[0] if rows[0][0] == b['step'] else None
            released = first if b['parent'] == -1 else None
            hull = next(((s, r) for s, r in rows if 'hull' in r[9] or 'run' in r[9]), None)
            for pick in (released, hull):
                if pick is None or pick[0] in judged:
                    continue
                judged.add(pick[0])
                step, r = pick
                v, plain = self.reference(step, r)
                if v is None:
                    self.unjudged += 1
                    continue
                self.first_step.append((r[6] / (2 * v + g_dt), over(r[6], plain), r[1],
                                        step - self.first, 'push' if r[10] is not None else 'hull'))
                line = 2 * v + g_dt
                start = self.before(b, rows, step)
                net = sum(x[4] for x in r[9].values())
                self.judged.append({
                    'birth': b['birth'], 'parent': b['parent'], 'freed': b['freed'], 'kg': r[1],
                    'at': step - self.first, 'clause': 'release' if pick is released else 'hull step',
                    'start': start, 'end': self.energy_speed(r), 'line': line, 'net': net,
                    'rounding': 0.005 * len(r[9]), 'carried': start > line,
                    'kinds': {k: round(x[4], 2) for k, x in r[9].items()},
                })
            for step, r in rows:
                if step not in judged and r[10] is not None:
                    self.later.append((r[6] / (2 * max(r[10], r[11]) + g_dt), over(r[6], r[10])))
            if released:
                kinds = released[1][9]
                if 'static' in kinds:
                    pen = kinds['static'][1]
                    self.terrain.append(pen)
                    if census is not None:
                        ds = census['slope'].get(b['construction'])
                        ls = [census['diameter'].get((b['construction'], c), 0.0) for c in b['chunks']]
                        limit = TAU + (ds or 0.0) * max(ls) / 4
                        if pen > limit:
                            self.ground_breaches.append((pen, limit, b['chunks']))
                if 'hull' in kinds:
                    self.hull_pen.append(kinds['hull'][1])
        held = {}
        for b in self.births:
            for c in b['chunks']:
                held.setdefault((b['construction'], c), []).append(b['step'])
        self.unheld = 0
        self.freed_by_1s = set()
        for f in self.freed:
            for construction, c in f['freed']:
                if f['step'] <= self.first + round(1.0 / self.dt):
                    self.freed_by_1s.add((construction, c))
                if not any(f['step'] <= s <= f['step'] + 2 for s in held.get((construction, c), [])):
                    self.unheld += 1

    def fails(self):
        """Kill line 1's judged steps that fail: by energy speed, by contact energy, or both."""
        out = []
        for j in self.judged:
            if j['carried']:
                continue
            why = ('speed' if j['end'] > j['line'] else '') + ('energy' if j['net'] > j['rounding'] else '')
            if why:
                out.append((why, j))
        return out

    def restated(self):
        """(judged, carried, failing by speed, failing by energy, highest end over line, largest net J)
        over the judged steps not carried, the carried counted apart."""
        free = [j for j in self.judged if not j['carried']]
        fails = self.fails()
        return (len(self.judged), len(self.judged) - len(free),
                sum(1 for why, _ in fails if 'speed' in why), sum(1 for why, _ in fails if 'energy' in why),
                max((j['end'] / j['line'] for j in free), default=None),
                max((j['net'] for j in free), default=None))

    def law_per_tick(self):
        us, ticks = sum(x for x, _ in self.law_us), sum(t for _, t in self.law_us)
        return us / ticks if ticks else None


def load_census(path):
    out = {'slope': {}, 'diameter': {}, 'rows': [], 'constructions': []}
    for line in open(path):
        d = json.loads(line)
        if 'chunk' in d:
            out['rows'].append(d)
        elif 'construction' in d and 'ordinal' in d:
            out['constructions'].append(d)
    ordinal = {c['construction']: c['ordinal'] for c in out['constructions']}
    for c in out['constructions']:
        out['slope'][c['ordinal']] = c['slope_change']
    for r in out['rows']:
        out['diameter'][(ordinal[r['instance']], r['chunk'])] = r['diameter']
    return out


def fmt(x, p=2):
    return '-' if x is None else f'{x:.{p}f}'


def main():
    runs = sys.argv[1]
    census_dir = sys.argv[2] if len(sys.argv) > 2 else None
    censuses = {}
    if census_dir:
        for path in glob.glob(f'{census_dir}/census-build-*.jsonl'):
            bake = os.path.basename(path)[len('census-build-'): -len('.jsonl')]
            censuses[bake] = load_census(path)
    starts = []
    for path in sorted(glob.glob(f'{runs}/*.jsonl')):
        s = Start(path)
        if s.done is None:
            print(f'{path}: NOT DONE')
            continue
        s.read(censuses.get(s.bake) if s.arm == 'build' else None)
        starts.append(s)
    stock = {}
    for s in starts:
        if s.arm == 'stock':
            stock.setdefault((s.bake, s.pose), []).append(s.at(0.25))
    print('start | hull m/s +0.25 +1 s | freed by 1 s | first/hull-step over 2V + g dt: count, highest '
          '(over 2V alone) | later over 2x pusher + g dt: count, highest (over 2x pusher alone) | '
          'birth overlap terrain med/max, hull med/max m | law us/tick | overdraw J | line 1 restated: '
          'judged (carried), failing by speed, by energy; highest end speed over line, largest net J | kills')
    for s in starts:
        over = [m for m, *_ in s.first_step if m > 1]
        literal = [m for _, m, *_ in s.first_step if m > 1]
        later = [m for m, _ in s.later if m > 1]
        later_literal = [m for _, m in s.later if m > 1]
        judged, carried, by_speed, by_energy, top, net = s.restated()
        kills = []
        if s.arm == 'build':
            if s.fails():
                kills.append('1')
            ref = median(stock.get((s.bake, s.pose), []))
            if ref is not None and s.at(0.25) is not None and s.at(0.25) < 0.5 * ref:
                kills.append('2')
            if s.ground_breaches:
                kills.append('3')
            if s.panics or s.unheld:
                kills.append('4')
        print(f'{s.arm}-{s.bake}-{s.drive} | {fmt(s.at(0.25))} {fmt(s.at(1.0))} | {len(s.freed_by_1s)} | '
              f'{len(over)}, {fmt(max((m for m, *_ in s.first_step), default=None))} ({len(literal)}) | '
              f'{len(later)}, {fmt(max((m for m, _ in s.later), default=None))} ({len(later_literal)}) | '
              f'{fmt(median(s.terrain), 3)}/{fmt(max(s.terrain, default=None), 3)}, '
              f'{fmt(median(s.hull_pen), 3)}/{fmt(max(s.hull_pen, default=None), 3)} | '
              f'{fmt(s.law_per_tick(), 0)} | {s.done["overdraw"]:.1f} | '
              f'{judged} ({carried}), {by_speed}, {by_energy}; {fmt(top)}, {fmt(net)} | {",".join(kills) or "none"}'
              f'{" panics " + str(s.panics) if s.panics else ""}{" unheld " + str(s.unheld) if s.unheld else ""}'
              f'{" unjudged " + str(s.unjudged) if s.unjudged else ""}')
        for pen, limit, chunks in s.ground_breaches:
            print(f'    kill 3: born {pen:.3f} m in the terrain past {limit:.3f} m, chunks {chunks}')
        for m, plain, kg, rel, by in s.first_step:
            if m > 1:
                print(f'    over: {m:.2f} x (2V + g dt), {plain:.2f} x 2V ({by}), {kg:.0f} kg, step +{rel}')
        for why, j in s.fails():
            print(f"    line 1 fails by {why}: piece {j['birth']} ({j['clause']} +{j['at']}, parent {j['parent']}, "
                  f"freed {j['freed']}) {j['kg']:.0f} kg, energy speed {j['start']:.2f} -> {j['end']:.2f} m/s "
                  f"against {j['line']:.2f}, net {j['net']:.2f} J {j['kinds']}")
    print()
    print('arm bake pose | medians: hull +0.25, +1 s | freed by 1 s | first-step over 2V (sum), highest | '
          'later over 2x pusher (sum), highest | birth overlap terrain median, deepest; hull median, deepest | '
          'law us/tick | largest overdraw J | line 1 restated (sums): judged (carried), failing by speed, '
          'by energy; highest end speed over line, largest net J')
    groups = {}
    for s in starts:
        groups.setdefault((s.arm, s.bake, s.pose), []).append(s)
    for (arm, bake, pose), ss in sorted(groups.items()):
        terrain = [p for s in ss for p in s.terrain]
        hull = [p for s in ss for p in s.hull_pen]
        r = [s.restated() for s in ss]
        tops = [x[4] for x in r if x[4] is not None]
        nets = [x[5] for x in r if x[5] is not None]
        restated = (f'{sum(x[0] for x in r)} ({sum(x[1] for x in r)}), {sum(x[2] for x in r)}, '
                    f'{sum(x[3] for x in r)}; {fmt(max(tops, default=None))}, {fmt(max(nets, default=None))}')
        print(f'{arm} {bake} {pose} | {fmt(median([s.at(0.25) for s in ss]))}, {fmt(median([s.at(1.0) for s in ss]))} | '
              f'{median([len(s.freed_by_1s) for s in ss])} | '
              f'{sum(1 for s in ss for m, *_ in s.first_step if m > 1)}, '
              f'{fmt(max((m for s in ss for m, *_ in s.first_step), default=None))} | '
              f'{sum(1 for s in ss for m, _ in s.later if m > 1)}, {fmt(max((m for s in ss for m, _ in s.later), default=None))} | '
              f'{fmt(median(terrain), 3)}, {fmt(max(terrain, default=None), 3)}; '
              f'{fmt(median(hull), 3)}, {fmt(max(hull, default=None), 3)} | '
              f'{fmt(median([s.law_per_tick() for s in ss if s.law_per_tick() is not None]), 0)} | '
              f'{max(s.done["overdraw"] for s in ss):.1f} | {restated}')


if __name__ == '__main__':
    main()
