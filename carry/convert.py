"""convert.py: a recorded drive of the video game (blocks, joints, tons; game state only) as the numbers `ask` reads."""
import collections, gzip, json, struct, sys
import numpy as np
from scipy.optimize import nnls
from scipy.spatial import ConvexHull

BODY = np.dtype([('id', '<u4'), ('c', '<u4'), ('chunk', '<u4'), ('asleep', '<u4'), ('kg', '<f4'), ('com', '<f4', 3), ('v', '<f4', 3), ('w', '<f4', 3)])
POINT = np.dtype([('kind', '<u4'), ('body', '<u4'), ('c', '<u4'), ('chunk', '<u4'), ('other', '<u4'), ('at', '<f4', 3), ('n', '<f4', 3), ('f', '<f4', 3), ('held', '<f4'), ('mu', '<f4')])
STILL = 0.05  # m/s: a loose piece slower than this is at rest here (a reading of this script, no law's)
num = lambda v: ' '.join(repr(float(x)) for x in np.asarray(v, float).ravel())


def records(path):
    with (gzip.open(path) if path.endswith('.gz') else open(path, 'rb')) as f:
        while True:
            head = f.read(5)
            if len(head) < 5: return
            size = struct.unpack('<I', head[1:])[0]; body = f.read(size)
            if len(body) < size: return
            yield chr(head[0]), body


def solid(points):
    """Volume, centroid and inertia about the centroid per unit density of a convex hull."""
    h = ConvexHull(points); o = points[h.vertices].mean(0); vol = 0.0; first = np.zeros(3); second = np.zeros((3, 3))
    for tri in h.simplices:
        a, b, c = points[tri] - o; v = abs(a @ np.cross(b, c)) / 6; vol += v; first += (a + b + c) / 4 * v; s = a + b + c
        second += v / 20 * (np.outer(a, a) + np.outer(b, b) + np.outer(c, c) + np.outer(s, s))
    com = first / vol; second -= vol * np.outer(com, com)
    return vol, o + com, np.eye(3) * np.trace(second) - second


def tangents(n):
    u = np.cross(n, [1.0, 0, 0] if abs(n[0]) < 0.9 else [0, 1.0, 0]); u /= np.linalg.norm(u)
    return u, np.cross(n, u)


def face(points, n, centre):
    """Second moments of a face over its area: its rotation quadratic and its polar one."""
    r = points - centre; second = np.zeros((3, 3)); area = 0.0
    for p, q in zip(r, np.roll(r, -1, 0)):
        t = abs(n @ np.cross(p, q)) / 2; area += t
        second += (np.outer(p, p) + np.outer(q, q) + np.outer(p + q, p + q)) * t / 12
    return second / area, np.trace(second) / area, area


def bond(poly, n, centre, area, tensile, bending, cohesion):
    """Where a whole bond's pull and push act, the least force there, its slide's span and its twist (`hold.Hold`)."""
    u, v = tangents(n); second, polar, _ = face(poly, n, centre); k = len(poly); pts = []
    for i in range(k):
        p, q = poly[i] - centre, poly[(i + 1) % k] - centre
        if np.linalg.norm(q - p) < 1e-9: continue
        nu = np.cross(q - p, n); nu /= np.linalg.norm(nu)
        if nu @ p < 0: nu = -nu
        e = nu @ p
        if e > 1e-9: pts.append(-(bending / tensile) * (second @ nu) / e)
    pts = np.array(pts); A = np.stack([np.ones(len(pts)), pts @ u, pts @ v]); w0 = np.full(len(pts), 1 / len(pts))
    w = w0 + A.T @ np.linalg.lstsq(A @ A.T, np.array([1.0, 0, 0]) - A @ w0, rcond=None)[0]
    if w.min() < 0: w = nnls(np.vstack([A * 1e3, np.eye(len(pts)) * 1e-3]), np.concatenate([[1e3, 0, 0], w0 * 1e-3]))[0]
    return centre + pts, -tensile * area * w, cohesion * area / (2 * (np.cos(np.pi / 8) + np.cos(3 * np.pi / 8))), cohesion * area * np.sqrt(polar)


class House:
    def __init__(self, head):
        self.h = head; C = head['chunks']; self.kg = np.array([c[0] for c in C]); self.buried = np.array([c[1] for c in C], bool)
        self.element = [head['elements'][c[2]] for c in C]; self.com = np.zeros((len(C), 3)); self.inertia = np.zeros((len(C), 3, 3)); self.radius = np.zeros(len(C)); self.off = 0.0
        for i, c in enumerate(C):
            pts = np.array(c[4], float); vol, com, inertia = solid(pts); self.off = max(self.off, float(np.linalg.norm(com - c[3])))
            self.com[i] = com; self.inertia[i] = inertia * self.kg[i] / vol; self.radius[i] = np.sqrt(((pts - com) ** 2).sum(1).max())
        self.ends = [(j[0], j[1]) for j in head['joints']]
        self.p = np.array(head['p'], float); x, y, z, w = np.array(head['q'], float) / np.linalg.norm(head['q'])
        self.R = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - w * z), 2 * (x * z + w * y)], [2 * (x * y + w * z), 1 - 2 * (x * x + z * z), 2 * (y * z - w * x)], [2 * (x * z - w * y), 2 * (y * z + w * x), 1 - 2 * (x * x + y * y)]])
        self.near = collections.defaultdict(set)
        for a, b in self.ends:
            if b >= 0: self.near[a].add(b); self.near[b].add(a)

    def write(self, path):
        with open(path, 'w') as f:
            f.write(f"{len(self.kg)} {len(self.ends)}\n")
            for i in range(len(self.kg)): f.write(f"{int(self.buried[i])} {num([self.kg[i]])} {num(self.com[i])} {num(self.inertia[i])} {num([self.radius[i]])}\n")
            for a, b, n, corners, centre, area, mu, planes in self.h['joints']:
                n = np.array(n); poly = np.array(corners); centre = np.array(centre); u, v = tangents(n)
                f.write(f"{a} {b} {int(bool(planes))} {num(n)} {num(u)} {num(v)} {num([mu])} {len(poly)} {num(poly)}")
                if planes:
                    _, share, tensile, bending, cohesion = planes[0]  # a wood seam: the plane across the grain, its share of the area
                    pts, lo, h, twist = bond(poly, n, centre, area * share, tensile, bending, cohesion)
                    f.write(f" {num(centre)} {len(pts)} {num(pts)} {num(lo)} {num([h, twist])}")
                f.write('\n')


def state_line(s, count):
    dry = sorted(set(s['cracked']) | set(s['separated']))
    return f"1 {len(s['gone'])} {' '.join(map(str, s['gone']))} {len(dry)} {' '.join(map(str, dry))}"


class Drive:
    """A recording read whole: the buildings' heads, and tick by tick the centre's state, the bodies and the points."""

    def __init__(self, path, centre=None):
        self.heads = {}; self.states = collections.defaultdict(list); self.names = {}; self.ticks = []; bodies = None; started = None
        for tag, body in records(path):
            if tag == 'H': h = json.loads(body); self.heads[h['c']] = h
            elif tag == 'S': s = json.loads(body); self.states[s['c']].append(s)
            elif tag == 'N': n = json.loads(body); self.names[n['id']] = n
            elif tag == 'B': bodies = (struct.unpack('<I', body[:4])[0], np.frombuffer(body[4:], BODY))
            elif tag == 'P':
                t = struct.unpack('<I', body[:4])[0]; assert t == bodies[0]; self.ticks.append((t, bodies[1], np.frombuffer(body[4:], POINT)))
        self.c = next((c for c, h in self.heads.items() if h['id'] == centre), None)

    def heard(self):
        """Per tick, the points that bear on standing matter with the sleepers' last ones kept: (t, bodies by id, points, class)."""
        kept = {}
        for t, bodies, points in self.ticks:
            asleep = set(bodies['id'][bodies['asleep'] == 1].tolist()); here = set(points['body'].tolist()); by = {int(b['id']): b for b in bodies}
            for i in list(kept):
                if i not in asleep or i in here: del kept[i]
            whole = np.concatenate([points] + [kept[i] for i in sorted(kept)]) if kept else points
            for i in here:
                kept[i] = points[points['body'] == i] if i in by and by[i]['c'] != 0xffffffff else points[:0]
            pushed = set(whole['body'][whole['kind'] == 3].tolist()); cls = np.zeros(len(whole), int)
            slow = {i for i, b in by.items() if b['asleep'] or (np.linalg.norm(b['v']) < STILL and np.linalg.norm(b['w']) < 4 * STILL)}
            for k, (kind, i) in enumerate(zip(whole['kind'].tolist(), whole['body'].tolist())):
                cls[k] = 0 if kind in (4, 5) else 2 if i in slow and i not in pushed else 1
            yield t, by, whole, cls


def walk(drive, house, path):
    """The centre's states and loads; returns what the pieces at rest weigh and press at the end."""
    c = drive.c; states = {s['t']: s for s in drive.states[c]}; order = sorted(states); lines = []; last = None; begun = False; end = None; loud = []
    for t, by, pts, cls in drive.heard():
        s = states.get(t)
        if not begun and s is None and order and t < order[0]: s = None
        on = (np.isin(pts['kind'], (0, 4, 5))) & (pts['c'] == c) & (pts['held'] > 0); q = pts[on]; k = cls[on]
        f = (q['f'].astype(float) * q['held'][:, None].astype(float)) @ house.R; at = (q['at'].astype(float) - house.p) @ house.R
        m = np.cross(at - house.com[q['chunk']], f); sums = {}
        for i in range(len(q)): key = (int(q['chunk'][i]), int(k[i])); sums[key] = sums.get(key, 0) + np.concatenate([f[i], m[i]])
        text = f"{t} "
        if not begun: text += state_line(s or {'gone': [], 'cracked': [], 'separated': []}, len(house.ends)); begun = True
        else: text += state_line(s, len(house.ends)) if s else '0'
        text += f" {len(sums)}" + ''.join(f" {b} {z} {num(v)}" for (b, z), v in sorted(sums.items())); lines.append(text)
        loud.append((t, float(np.linalg.norm(f[k == 0], axis=1).sum()), float(np.linalg.norm(f[k == 1], axis=1).sum()), float(np.linalg.norm(f[k == 2], axis=1).sum()), float(-f[k == 2][:, 1].sum())))
        end = (t, by, pts, cls)
    with open(path, 'w') as f: f.write(f"{len(lines)}\n" + '\n'.join(lines) + '\n')
    return end, loud


def rest(drive, end):
    """The pieces at rest at the end: each connected heap's weight, what the ground and the standing blocks bear of it, and the
    plain sum of the forces between it and what stands."""
    t, by, pts, cls = end; pieces = {i: b for i, b in by.items() if b['c'] != 0xffffffff}
    f = pts['f'].astype(float); h = pts['held'][:, None].astype(float); up = collections.defaultdict(float); held = collections.defaultdict(float); plain = collections.defaultdict(float)
    for k in range(len(pts)):
        i, kind = int(pts['body'][k]), int(pts['kind'][k])
        if kind in (0, 1): up[i] -= f[k][1]; held[i] -= f[k][1] * h[k][0]
        if kind == 0: plain[i] += float(np.linalg.norm(f[k]) * h[k][0])
    kg = sum(float(b['kg']) for b in pieces.values()); on = sum(-f[pts['kind'] == 0][:, 1]); onh = sum(-(f * h)[pts['kind'] == 0][:, 1]); ground = sum(-f[pts['kind'] == 1][:, 1]); groundh = sum(-(f * h)[pts['kind'] == 1][:, 1])
    return dict(t=t, pieces=len(pieces), asleep=sum(int(b['asleep']) for b in pieces.values()), weight_kN=round(kg * 9.81 / 1e3, 1), down_on_standing_kN=round(on / 1e3, 1), of_it_held_kN=round(onh / 1e3, 1),
                down_on_ground_kN=round(ground / 1e3, 1), of_that_held_kN=round(groundh / 1e3, 1), plain_sum_on_standing_kN=round(sum(plain.values()) / 1e3, 1))


if __name__ == '__main__':
    what, path, out = sys.argv[1:4]
    if what == 'heads':
        d = Drive(path); seen = {}
        for c, h in sorted(d.heads.items()):
            house = House(h); name = f"{h['asset']}--{h['id']}"; house.write(f"{out}/{name}.house"); s = d.states[c][:1]
            with open(f"{out}/{name}.walk", 'w') as f: f.write(f"1\n0 {state_line(s[0] if s and s[0]['t'] == d.ticks[0][0] else {'gone': [], 'cracked': [], 'separated': []}, 0)} 0\n")
            print(f"HEAD {name} blocks {len(house.kg)} joints {len(house.ends)} t {house.kg.sum() / 1e3:.1f} soil {int(house.buried.sum())} centroid off by {house.off:.4f} first state at {s[0]['t'] if s else None} of {d.ticks[0][0]}", flush=True)
    else:
        name = path.split('/')[-1].split('.')[0]; d = Drive(path, json.load(open(path.rsplit('/', 1)[0] + f'/{name}.recipe.json'))['instance'])
        house = House(d.heads[d.c]); house.write(f"{out}/{name}.house"); end, loud = walk(d, house, f"{out}/{name}.walk"); r = rest(d, end)
        last = d.states[d.c][-1] if d.states[d.c] else None
        info = dict(name=name, ticks=len(d.ticks), states=len(d.states[d.c]), first=d.ticks[0][0], gone_t=round(float(house.kg[last['gone']].sum()) / 1e3, 2) if last else 0, dry=len(set(last['cracked']) | set(last['separated'])) if last else 0,
                    most_tank_kN=round(max(l[1] for l in loud) / 1e3, 1), most_moving_kN=round(max(l[2] for l in loud) / 1e3, 1), most_rest_kN=round(max(l[3] for l in loud) / 1e3, 1), rest=r)
        json.dump(dict(info, loud=loud), open(f"{out}/{name}.info.json", 'w')); print('DRIVE', json.dumps(info), flush=True)
