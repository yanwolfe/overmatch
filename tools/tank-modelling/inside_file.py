"""inside_file.py <tank> <racks.json> <the tank's id there> <year>=<pack> [<year>=<pack> ...] <out folder>
    writes <out folder>/<tank>.inside.glb, <tank>.inside.ron and <tank>.words.ron: a tank's inside as the game's Garage draws it, and what a player reads of its parts.

Subject: a video game's vehicle; game state only. Run in the repository's root, with a Python that has numpy.
<tank> is a folder of assets/: its sheet and its model say what the game has already. A <pack> is the tank of one year as the tank viewer's packer leaves it (tank.json, tank.bin), so page and game are made from one thing.

The model: metres, Y up, nose to -Z, as <tank>.glb. Joints stand where the pack's rig has them, unturned, named as in the game. Under a joint hangs one mesh for each part and each joint a piece of it moves with, `<Part>_Inside`, `_on_<Joint>` for the joints after its first,
and `_<year>` where the years' shapes differ; its colours are in the vertices, and its materials are SHINE, by how a thing shines; what wears a material of the game that takes a tank's paint is `coat`, and has no colour of its own. One shell of each round lies along +X, its base at the origin, under the round's name; where each lies is the sheet's to say.
Beside it, the inside's own sheet: `replaced`, the game's nodes that the inside draws better (each that has a `_Look`, and what show.REPLACED names: what the inside cuts otherwise), `places`, the shell the tank's drawings put in each of the sheet's places, and `moving`, what its joints follow (src/tank_viewer/moving.rs), from the packs' rigs. The words: as src/kind/words.rs reads them.
What is wrong stops it, with every fault named; nothing is written then."""
import itertools, json, pathlib, re, struct, sys
import numpy as np
sys.dont_write_bytecode = True; sys.path.insert(0, 'scripts/prop'); import ron  # noqa: E702
MOST = 16_000_000                                                       # bytes of the model: the garage loads it beside both tanks
SHINE = dict(paint=(0., .55), steel=(.6, .42), cloth=(0., .85), glass=(0., .12),          # metallic, roughness: taste
             coat=(0., .9))                                             # the tank's own paint, which the game gives it (COAT in src/tank_viewer/inside.rs)
LAYERS = dict(armour='Armour', fittings='Fittings', gear='Gear', drive='Drive', cooling='Cooling', gun='Gun', shells='Shells', crew='Crew')
LETTERS = {*map(chr, range(0x20, 0x7f)), *'…—–°×±'}                     # src/tests/ui_ascii.rs
INSIDE = {ron.Call(f, ()) for f in ('Engine', 'Transmission', 'Breech')}
BAD, NOTE = [], []
UP = np.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]], float)                # the pack's X right, Y nose, Z up -> the game's


def model(path):
    """The game's model: {node: (its parent, its place, whether it has a mesh)}."""
    with open(path, 'rb') as f: f.read(12); size, _ = struct.unpack('<I4s', f.read(8)); g = json.loads(f.read(size))
    up = {c: i for i, n in enumerate(g['nodes']) for c in n.get('children', [])}; out = {}
    def place(i): return np.array(g['nodes'][i].get('translation', (0, 0, 0)), float) + (place(up[i]) if i in up else 0)
    for i, n in enumerate(g['nodes']): out[n['name']] = (g['nodes'][up[i]]['name'] if i in up else None, place(i), 'mesh' in n)
    return out


def painted():
    """The game's materials that take a tank's paint."""
    materials, visuals = (ron.parse(pathlib.Path(f'assets/materials/{f}.ron').read_text())[k] for f, k in (('materials', 'substances'), ('visuals', 'visuals')))
    takes = {k for k, v in visuals.items() if v.get('takes_paint')}
    return {k for k, v in materials.items() if isinstance(v, dict) and v.get('visual') in takes}


class Pack:
    """One year of the tank."""
    def __init__(self, folder, year):
        d = pathlib.Path(folder); self.year, self.tank, self.bin = year, json.loads((d / 'tank.json').read_text()), (d / 'tank.bin').read_bytes()
        self.nodes = {'Hull': dict(up=None, at=[0, 0, 0]), **self.tank['rig']['nodes']}
    def corners(self, g):
        """places in metres, and normals"""
        n = g['n']; P = np.frombuffer(self.bin, '<i2', n * 4, g['at']).reshape(-1, 4)[:, :3]; N = np.frombuffer(self.bin, 'i1', n * 4, g['at'] + n * 8).reshape(-1, 4)[:, :3]
        return P * (g['scale'] / 32767), N / 127.
    def placed(self, g, i, joint):
        """instance `i` of a mesh, from `joint`'s place, in the game's axes"""
        P, N = self.corners(g); M = np.array(g['inst'][i], float).reshape(4, 4).T
        P = P @ M[:3, :3].T + M[:3, 3] - np.array(self.nodes[joint]['at']); N = N @ np.linalg.inv(M[:3, :3])
        if np.linalg.det(M[:3, :3]) < 0: P, N = (q.reshape(-1, 3, 3)[:, ::-1].reshape(-1, 3) for q in (P, N))
        long = np.linalg.norm(N, axis=1)
        if (none := long < 1e-6).any():          # a corner of a sliver, whose own normal the packer lost: its triangle's
            T = P.reshape(-1, 3, 3); face = np.repeat(np.cross(T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]), 3, 0)
            N = np.where(none[:, None], face + (np.abs(face).max(1) == 0)[:, None] * [0, 0, 1.], N); long = np.linalg.norm(N, axis=1)
        return P @ UP.T, (N / long[:, None]) @ UP.T


class Shape:
    """Triangles by how they shine, their corners shared."""
    def __init__(self): self.by = {}
    def add(self, shine, P, N, colour):
        a = np.empty((len(P), 9), 'f4'); a[:, :3] = np.round(P, 5) + 0.; a[:, 3:6] = np.round(N, 3) + 0.; a[:, 6:] = colour; self.by.setdefault(shine, []).append(a)
    def done(self):
        self.out = {}
        for k in SHINE:
            if k not in self.by: continue
            a = np.concatenate(self.by[k]); _, i = np.unique(a[:, :3], axis=0, return_inverse=True); t = i.reshape(-1, 3)
            a = a.reshape(-1, 3, 9)[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]          # without the triangles that have no area
            u, i = np.unique(a.reshape(-1, 9), axis=0, return_inverse=True); self.out[k] = u, i.reshape(-1).astype('u4')
        self.key = tuple((k, u.tobytes(), i.tobytes()) for k, (u, i) in self.out.items()); self.triangles = sum(len(i) // 3 for _, i in self.out.values()); return self
    def loose(self):
        """how many edges are not met by one running the other way: 0 where what shines in each way closes by itself, for the game draws and cuts each as one mesh"""
        def of(u, i):
            _, c = np.unique(u[i][:, :3], axis=0, return_inverse=True); t = c.reshape(-1, 3).astype('i8'); n = t.max() + 1
            there = np.concatenate([t[:, k] * n + t[:, (k + 1) % 3] for k in range(3)]); back = (there % n) * n + there // n
            ids, at = np.unique(np.concatenate([there, back]), return_inverse=True); count = lambda q: np.bincount(q, minlength=len(ids))
            return int(np.abs(count(at[:len(there)]) - count(at[len(there):])).sum() // 2)
        return sum(of(u, i) for u, i in self.out.values())


def sides(piece):
    """left, right and what is between them, each a list; a side counts where the other stands in the piece too: Saw_Handle_R is the rear one"""
    by = {}; other = lambda n: re.sub(r'_([LR])(?=_|$)', lambda m: '_' + 'RL'['LR'.index(m[1])], n, count=1)
    for n in piece: by.setdefault(re.search(r'_([LR])(?=_|$)', n)[1] if other(n) != n and other(n) in piece else '', []).append(n)
    return [by[k] for k in sorted(by)]
def bare(name): return re.sub(r'\.\d+$', '', name.split('@')[0])
def side(part): return re.sub(r'_[LR]$', '', part)
def sheet_years(sheet, year):
    """The empties of `year`'s makes and of the other years', and the volumes a round meets in it."""
    on, off, met = set(), set(), dict(sheet['shared']['volumes'])
    for make in (m for makes in sheet['varies'].values() for m in makes):
        (on if year in make['years'] else off).update(make.get('parts', []))
        if year in make['years']: met.update(make.get('volumes', {}))
    return on, off - on, met


def enclosed(volumes):
    """The components behind the closed armour, which the game never draws (`tank::proxy_of`)."""
    def there(v): return there(volumes[v['part_of']]) if 'part_of' in v else 'crew' in v or v.get('function') in INSIDE
    return {n for n, v in volumes.items() if there(v)}


def in_view(game, sheet, off, met):
    """The nodes the game draws in a year: not those of another year's makes, nor its shadows, collision shapes, compartments, what stands enclosed, and marker, `Link_Box` (src/track/marker_model.rs)."""
    shared = sheet['shared']; proxies = {*shared['shadow_proxies'], *(c['node'] for c in shared['colliders']), *shared['compartments'], *enclosed(met), 'Link_Box'}
    def there(n): return n is None or n not in off and there(game[n][0])
    return {n for n, (_, _, mesh) in game.items() if mesh and there(n) and n not in proxies}
def gather(pack, game, sheet, coated):
    """One year: {(part, joint): Shape} of what only the inside has, {part: the game's nodes in it}, the nodes it draws better."""
    y = pack.year; _, off, met = sheet_years(sheet, y); drawn = in_view(game, sheet, off, met); shapes, nodes, better = {}, {}, set(pack.tank['replaced'])
    if lost := better - drawn: BAD.append(f'{y}: show.REPLACED names what the game does not draw: {sorted(lost)}')
    for g in pack.tank['meshes']:
        if g['layer'] == 'round' or g['part'] == 'Shell': continue
        part = g.get('with') or g['part']
        for i, (name, joint) in enumerate(zip(g['name'], g['on'], strict=True)):
            own = bare(name)
            if own in drawn: nodes.setdefault(part, set()).add(own); continue          # the game draws it already
            if 'shine' not in g: BAD.append(f'{y}: {name}: its material has no shine'); continue
            shine, colour = ('coat', (1, 1, 1)) if g['mat'] in coated else (g['shine'], g['col'])
            shapes.setdefault((part, joint), Shape()).add(shine, *pack.placed(g, i, joint), colour)
            if (stood := re.sub(r'_Look$', '', own)) in drawn:
                better.add(stood)
                if met.get(stood, {}).get('main'): nodes.setdefault(part, set()).add(stood)          # the armour label names every main plate
    named = {n for q in nodes.values() for n in q}
    if lost := {n for n, v in met.items() if v.get('main')} - named: BAD.append(f'{y}: main plates in no part: {sorted(lost)}')
    if lost := drawn - better - named: BAD.append(f'{y}: the game draws these and no part has them: {sorted(lost)}')
    return {k: s.done() for k, s in shapes.items()}, nodes, better


class Glb:
    def __init__(self): self.nodes, self.meshes, self.views, self.accessors, self.blob, self.size = [], [], [], [], [], 0
    def node(self, name, up=None, **k):
        assert name not in {n['name'] for n in self.nodes}, name; self.nodes.append(dict(name=name, **k)); i = len(self.nodes) - 1
        if up is not None: self.nodes[up].setdefault('children', []).append(i)
        return i
    def put(self, a, kind, component, target, **k):
        b = a.tobytes(); self.blob.append(b + b'\0' * (-len(b) % 4)); self.views.append(dict(buffer=0, byteOffset=self.size, byteLength=len(b), target=target)); self.size += len(self.blob[-1])
        self.accessors.append(dict(bufferView=len(self.views) - 1, componentType=component, count=len(a), type=kind, **k)); return len(self.accessors) - 1
    def mesh(self, name, shape):
        prims = []
        for k, (u, i) in shape.out.items():
            place = u[:, :3].astype('<f4'); normal = (u[:, 3:6] / np.linalg.norm(u[:, 3:6], axis=1)[:, None]).astype('<f4')
            colour = np.full((len(u), 4), 255, 'u1'); colour[:, :3] = np.round(np.clip(u[:, 6:], 0, 1) * 255)
            ends = {q: [float(c) for c in getattr(u[:, :3], q)(0)] for q in ('min', 'max')}; wide = len(u) >= 65536
            at = dict(POSITION=self.put(place, 'VEC3', 5126, 34962, **ends), NORMAL=self.put(normal, 'VEC3', 5126, 34962), COLOR_0=self.put(colour, 'VEC4', 5121, 34962, normalized=True))
            prims.append(dict(attributes=at, indices=self.put(i.astype('<u4' if wide else '<u2'), 'SCALAR', 5125 if wide else 5123, 34963), material=list(SHINE).index(k)))
        self.meshes.append(dict(name=name, primitives=prims)); return len(self.meshes) - 1
    def bytes(self):
        roots = sorted({*range(len(self.nodes))} - {c for n in self.nodes for c in n.get('children', [])})
        mats = [dict(name='Inside_' + k.title(), pbrMetallicRoughness=dict(metallicFactor=m, roughnessFactor=r)) for k, (m, r) in SHINE.items()]
        head = dict(asset=dict(version='2.0', generator='tools/tank-modelling/inside_file.py'), scene=0, scenes=[dict(name='Inside', nodes=roots)], nodes=self.nodes, meshes=self.meshes,
                    materials=mats, accessors=self.accessors, bufferViews=self.views, buffers=[dict(byteLength=self.size)])
        j = json.dumps(head, separators=(',', ':')).encode(); j += b' ' * (-len(j) % 4); b = b''.join(self.blob)
        return struct.pack('<4sII', b'glTF', 2, 28 + len(j) + len(b)) + struct.pack('<I4s', len(j), b'JSON') + j + struct.pack('<I4s', len(b), b'BIN\0') + b


def number(v): v = v[0] if isinstance(v, tuple) else v; return f'{v:.10g}'
def places(gun):
    """For each group of the sheet, where its shells lie: (the node, base and nose there), in the order they fill."""
    return [[(rack['on'], *place) for rack in group['racks'][0] for place in rack['places']] for group in single(gun, 'places')]
def figures(shared, game):
    """What the sheet says of the tank: the names a text may hold in braces, and how each is written, its unit left to the text: tonnes, degrees, centimetres, metres a second."""
    gun = next(w for w in shared['weapons'].values() if single(w, 'stowage')); up = gun['muzzle']
    while shared['servos'].get(up, {}).get('role') != ron.Call('Pitch', ()): up = game[up][0]
    travel = shared['servos'][up]['travel']; fired = ron.parse(pathlib.Path(f"assets/guns/{gun['gun']}.gun.ron").read_text())['ammunition']
    return {'mass': number(shared['mass'] / 1000), 'shells': str(sum(map(len, places(gun)))), 'belt': number(shared['belts']['unit']),
            'gun_up': number(travel['max']), 'gun_down': number(-travel['min']), 'recoil': number(gun['recoil']['max_length'][0] * 100),
            **{f'muzzle_speed {k}': number(v['muzzle_speed']) for k, v in fired.items()}}
def named_figures(part, words, asked, said):
    """`words` with the sheet's figures as names, at the places `asked` gives: '{mass} tonnes' for '32 tonnes'."""
    text = json.dumps(words, ensure_ascii=False)
    for a in asked:
        try: here = re.sub(r'\{([^}]*)\}', lambda m: said[m[1]], a)
        except KeyError as e: BAD.append(f'{part}: the sheet has no figure {e}'); continue
        if here not in text: BAD.append(f'{part}: the sheet says "{here}", and its words do not')
        text = text.replace(here, a)
    return json.loads(text)


def quoted(s):
    if odd := {c for c in s if c not in LETTERS}: BAD.append(f'letters the game has not, {sorted(odd)}: {s[:60]}')
    return json.dumps(s, ensure_ascii=False)
def card(c):
    pad = ' ' * 8
    def row(k, items): return f'{pad}    {k}: [' + ('\n' + ''.join(f'{pad}        {i},\n' for i in items) + f'{pad}    ' if items else '') + '],\n'
    rows = row('rows', [f'({quoted(a)}, {quoted(b)})' for a, b in c.get('rows', [])]) + row('more', map(quoted, c.get('more', []))) + row('sources', [quoted(a) for a, _ in c.get('src', [])])
    return f'(\n{pad}    name: {quoted(c["name"])},\n{pad}    what: {quoted(c["what"])},\n{rows}{pad})'


def single(weapon, field):
    """a list of a gun that is loaded shell by shell; empty for a machine gun"""
    m = weapon['fire_mode']; m = m.args[0] if isinstance(m, ron.Call) else m; return m.get(field, []) if isinstance(m, dict) else []


class Joints:
    """The tank's joints of all years, each put into the file with the first thing that hangs on it."""
    def __init__(self, packs, game, glb):
        self.rig, self.game, self.glb, self.index = {}, game, glb, {}
        for p in packs:
            for n, v in p.nodes.items():
                if n in self.rig and (self.rig[n]['up'], self.rig[n]['at']) != (v['up'], v['at']): BAD.append(f'the joint {n} is not at one place in all years')
                self.rig.setdefault(n, v)
    def place(self, n): return UP @ np.array(self.rig[n]['at'], float)
    def put(self, n):
        """its number in the file"""
        if n not in self.index:
            up, at = self.rig[n]['up'], self.place(n)
            above = self.put(up) if up else None
            if n in self.game and np.abs(self.game[n][1] - at).max() > 1e-4: BAD.append(f'the joint {n} is at {at.round(4)} here and at {self.game[n][1].round(4)} in the game')
            here = at - (self.place(up) if up else 0)
            self.index[n] = self.glb.node(n, above, translation=[round(float(c), 6) + 0. for c in here])
        return self.index[n]


def draw_parts(glb, joints, got, why_open):
    """Puts every part's shapes into the file, one for all years where they are the same: {year: {part: its nodes}}, {node: its triangles}."""
    named, first, count = {y: {} for y in got}, {}, {}                  # `first`: the joint a part's plain name stands for
    big = lambda key: max(shapes[key].triangles for shapes, _, _ in got.values() if key in shapes)
    for key in sorted({k for shapes, _, _ in got.values() for k in shapes}, key=lambda k: (k[0], -big(k), k[1])):
        part, on = key
        name = f'{part}_Inside' + ('' if first.setdefault(part, on) == on else f'_on_{on}')
        have = {y: shapes[key] for y, (shapes, _, _) in got.items() if key in shapes}
        same = len({s.key for s in have.values()}) == 1
        for y, shape in have.items():
            n = name if same else f'{name}_{y}'
            named[y].setdefault(part, set()).add(n)
            if n in count: continue
            glb.node(n, joints.put(on), mesh=glb.mesh(n, shape)); count[n] = shape.triangles
            if edges := shape.loose():
                if part in why_open: NOTE.append(f'{n} does not close, {edges} edges: {why_open[part]}')
                else: BAD.append(f'{n}: {edges} edges are not closed, and show.OPEN gives no reason')
    return named, count


def lay_shells(glb, joints, pack, racks, shared):
    """Puts in one shell of each round: {round: its triangles}, and for each group of the sheet the (round, whether no other fits) of its places."""
    rounds = {s['round'] for w in shared['weapons'].values() for s in single(w, 'stowage')}
    ids = [k['id'] for k in racks['kinds']]; shells = {}
    if set(ids) != rounds: NOTE.append(f'rounds: the racks have {sorted(ids)}, the sheet {sorted(rounds)}')
    for g in pack.tank['meshes']:
        if g['part'] == 'Shell' and g['kind'] in rounds: shells.setdefault(g['kind'], Shape()).add(g['shine'], *pack.placed(g, 0, 'Hull'), g['col'])
    if lost := rounds - set(shells): BAD.append(f'no shell for {sorted(lost)}')
    for k, shape in sorted(shells.items()):
        glb.node(k, mesh=glb.mesh(k, shape.done()))
        if edges := shape.loose(): BAD.append(f'{k}: {edges} edges are not closed')
    held = [group for w in shared['weapons'].values() for group in places(w)]; lies = [[] for _ in held]; drawn = [[] for _ in held]
    for p in racks['places']:
        ends = [UP @ np.array(p[k], float) - joints.place(p['on']) for k in ('base', 'nose')]
        drawn[p['group']].append((p['on'], *ends)); lies[p['group']].append((ids[p['drawn']], len(p.get('fits', ids)) == 1))
    if (laid := [len(g) for g in drawn]) != (sheet := [len(g) for g in held]): BAD.append(f'places for shells: {laid} here, {sheet} in the sheet')
    for g, (here, there) in enumerate(zip(drawn, held)):
        for n, ((on, *ends), (node, *own)) in enumerate(zip(here, there)):
            if on != node or np.abs(np.array(ends) - np.array(own, float)).max() > 1e-4: BAD.append(f'the place {n} of group {g} is not where the sheet has it')
    return {k: s.triangles for k, s in sorted(shells.items())}, lies


def say(packs, got, named, shells, said):
    """What the lists say of each part: {part without its side: {year: its words, layers and pieces}}."""
    parts = {}
    for pack in packs:
        y, tank, groups = pack.year, pack.tank, {}
        for g in tank['meshes']:
            if g['layer'] != 'round' and 'with' not in g: groups.setdefault(g['part'], set()).add(g['group'])
        for p, w in tank['parts'].items():
            pieces = [[k] for k in sorted(shells)] if p == 'Shell' else [sorted(got[y][1].get(p, set())) + sorted(named[y].get(p, set()))]
            if not any(pieces): BAD.append(f'{y}: {p} has words and nothing to see'); continue
            if not (w.get('line') or w.get('card')): BAD.append(f'{y}: {p} does not say what it is: give it a line or a card')
            layers = [LAYERS[g] for g in LAYERS if g in {*groups[p], *w.get('also', [])}]
            asked = tank['figures'].get(p) or tank['figures'].get(side(p), [])
            words = named_figures(p, {k: w.get(k) for k in ('name', 'line', 'sure', 'how', 'card')}, asked, said)
            e = parts.setdefault(side(p), {}).setdefault(y, dict(words=words, layers=layers, pieces=[]))
            if (e['words'], e['layers']) != (words, layers): BAD.append(f'{y}: {p} says something else than its other side')
            e['pieces'] += pieces
    return parts


def entries(parts, game, years):
    """The words file's parts and their cards, as text: one entry for a part that is the same in every year, else one for each year; a card under the first part that has it."""
    out, cards, stands = [], {}, {}                                     # `stands`: {(year, node): the pieces it is in}
    inside = lambda e: [[n for n in p if n not in game] for p in e['pieces']]
    for part, by in sorted(parts.items()):
        first = next(iter(by.values()))
        if len({json.dumps([e['words'], e['layers'], inside(e)]) for e in by.values()}) == 1:
            together = [sorted({n for q in same for n in q}, key=lambda n: (n not in game, n)) for same in zip(*(e['pieces'] for e in by.values()), strict=True)]
            versions = [(part, first, together, [] if len(by) == len(years) else [*by])]
        else: versions = [(f'{part}_{y}', e, e['pieces'], [y]) for y, e in by.items()]
        for name, e, pieces, only in versions:
            pieces = [q for piece in pieces for q in sides(piece)]
            for y in only or years:
                for i, q in enumerate(pieces):
                    for n in q: stands.setdefault((y, n), set()).add(f'{name} {i}')
            about = e['words']['card'] and cards.setdefault(card(e['words']['card']), name)
            out.append(entry(name, e['words'], e['layers'], only, pieces, about))
    if twice := {k: sorted(v) for k, v in stands.items() if len(v) > 1}: BAD.append(f'nodes in two pieces: {twice}')
    return out, [f'        {quoted(name)}: {text},\n' for text, name in cards.items()]
def entry(name, w, layers, only, pieces, about):
    a, b, c = ' ' * 8, ' ' * 12, ' ' * 16
    rows = [f'name: {quoted(w["name"])}', *([f'line: {quoted(w["line"])}'] if w['line'] else []), f'sure: {w["sure"]}', f'how: {quoted(w["how"])}', f'layers: [{", ".join(layers)}]', *([f'years: {only}'] if only else [])]
    rows.append('pieces: [\n' + ''.join(f'{c}[{", ".join(map(quoted, q))}],\n' for q in pieces) + f'{b}]')
    if about: rows.append(f'card: {quoted(about)}')
    return f'{a}{quoted(name)}: (\n' + ''.join(f'{b}{r},\n' for r in rows) + f'{a}),\n'


def followed(rig):
    """{the rig's driver: (what the game calls it, how many of the rig's units one of the game's is)}; what follows another, such as a pedal, stands still there"""
    D = rig['drivers']; hand = 'motor' if 'motor' in D else 'hand'
    return {'yaw': ('Traverse', 1), hand: ('Traverse', 1), 'pitch': ('Elevation', 1), 'recoil': ('Recoil', 1000), 'wedge': ('Breech', D['wedge']['max']), 'trigger': ('Trigger', 1),
            'crank': ('Engine', 1), 'rpm': ('Revs', 1), **{k: (f'Lid({quoted(k)})', 1) for k, v in D.items() if 'hatch' in v['what']}}
def one_rig(packs):
    """The rigs of every year as one; of how far a hatch can open, the least."""
    rigs = [p.tank['rig'] for p in packs]; one = {k: {} for k in ('nodes', 'drivers')}
    for p, r in zip(packs, rigs):
        for k, has in one.items():
            for n, v in r[k].items():
                if has.setdefault(n, v) != v: BAD.append(f'{p.year}: {n} of the rig is not as in another year')
        if (r['shot'], r['open']['pitch']) != (rigs[0]['shot'], rigs[0]['open']['pitch']): BAD.append(f'{p.year}: a shot, or the heights the hatches were tried at, are not as in another year')
    lids = {k for r in rigs for k in r['open']} - {'pitch'}
    return dict(one, shot=rigs[0]['shot'], heights=rigs[0]['open']['pitch'], free={k: np.min([r['open'][k] for r in rigs if k in r['open']], axis=0) for k in sorted(lids)})
def moving(packs, joints, game):
    """The block `moving` as text: each joint of the model that the game's own has not, one with nothing of the inside on it too."""
    rig = one_rig(packs); names = followed(rig); number = lambda x: repr(round(float(x), 6) + 0.); on = {}
    for g in (g for p in packs for g in p.tank['meshes']):
        for n, j in zip(g.get('name', []), g['on']): on.setdefault(bare(n), set()).add(j)
    by = {n: [(names[k][0], f * names[k][1]) for k, f in v['by'].items()] if {*v['by']} <= {*names} else [] for n, v in rig['nodes'].items()}
    rides = {n: sorted(q for q, js in on.items() if js == {n} and q in game) if by[n] or v.get('off') else [] for n, v in rig['nodes'].items()}
    for n in sorted(rides):
        if rides[n] and n not in game: joints.put(n)
    rows, lids = [], {k for n in joints.index if n not in game and by[n] for k in rig['nodes'][n]['by']}
    for n in sorted({*joints.index} - {*game}):
        v = rig['nodes'][n]; axis = UP @ np.array(v['axis'], float); off = f"Some({quoted(v['off'])})" if v.get('off') else 'None'
        way = f"{v['how'].title()}s(({', '.join(map(number, axis / np.linalg.norm(axis)))}), [{', '.join(f'({k}, {number(f)})' for k, f in by[n])}])" if by[n] else 'Stays'
        rows.append(f"            {quoted(n)}: (moves: {way}, takes: [{', '.join(map(quoted, rides[n]))}], off: {off}),\n")
    curve = lambda k, unit: f"[{', '.join(f'({number(t)}, {number(x / unit)})' for t, x in rig['shot'][k])}]"
    line = lambda row: f"                    [{', '.join(map(number, row))}],\n"
    free = ''.join(f"                {quoted(k)}: [\n{''.join(map(line, t))}                ],\n" for k, t in rig['free'].items() if k in lids)
    trigger = f"Some({curve('trigger', 1)})" if 'trigger' in rig['shot'] else 'None'
    return f'''    moving: (
        joints: {{
{"".join(rows)}        }},
        lids: (
            heights: [{", ".join(map(number, rig['heights']))}],
            free: {{
{free}            }},
        ),
        shot: (recoil: {curve('recoil', max(x for _, x in rig['shot']['recoil']))}, breech: {curve('wedge', names['wedge'][1])}, trigger: {trigger}),
    ),
'''


def words_file(parts, cards):
    return f'''#![enable(implicit_some)]
// What a player reads of this tank, one text for all its years; written by tools/tank-modelling/inside_file.py from the lists of the tank viewer.
// `parts`: each thing one can point at. The nodes of one list light up together; left and right are two lists. They are the model's and the inside's, of every year that has them.
(
    parts: {{
{"".join(parts)}    }},
    cards: {{
{"".join(cards)}    }},
)
'''
def own_file(better, lies, moves):
    row = lambda group: ', '.join(f'(count: {len([*run])}, shell: {quoted(k)}{", only: true" if only else ", only: false"})' for (k, only), run in itertools.groupby(group))
    rows = ''.join(f'        [{row(group)}],\n' for group in lies)
    return f'''// The tank's inside as the Garage draws it; written with the model beside it by tools/tank-modelling/inside_file.py.
// `replaced`: nodes of the tank's own model that the inside draws better; not drawn while the inside is.
// `places`: for each group of the sheet, in the order its places fill, how many in a row and the shell the tank's drawings put there. `only`: no other kind fits.
// `moving`: `joints`, those of the model beside this that the tank's own has not: about or along which axis each moves, and how far for each unit of what it follows, degrees, or metres for a slide; `takes`,
// the nodes of the tank's own model that ride there; `off`, the hatch that is only open with it taken off. `lids`: how far a hatch can open beside the gun, a row for each height of it, in 72nds of the
// turret's circle to the left. `shot`: by seconds, how far the barrel is back, 1 being the sheet's `max_length`, and how far breech and trigger are open and pulled.
(
    replaced: [{", ".join(map(quoted, better))}],
    places: [
{rows}    ],
{moves})
'''


def main():
    tank, racks, there, *packs, out = sys.argv[1:]; home = pathlib.Path('assets') / tank
    game = model(home / f'{tank}.glb'); sheet = ron.parse((home / f'{tank}.tank.ron').read_text()); racks = json.loads(pathlib.Path(racks).read_text())[there]
    packs = [Pack(f, int(y)) for y, f in (p.split('=', 1) for p in packs)]; years = [p.year for p in packs]
    assert sorted(years) == sorted(sheet['versions']), f'the sheet has the years {sheet["versions"]}'
    coated = painted(); got = {p.year: gather(p, game, sheet, coated) for p in packs}; better = sorted({n for _, _, q in got.values() for n in q}); said = figures(sheet['shared'], game)

    glb = Glb(); joints = Joints(packs, game, glb)
    may_open = {k: v for p in packs for k, v in p.tank['open'].items()}; crew = {g['part'] for p in packs for g in p.tank['meshes'] if g['group'] == 'crew'}
    if cut := sorted({*may_open} - crew): BAD.append(f'show.OPEN: {cut} are not of the crew, the one layer that the Garage never cuts')
    named, count = draw_parts(glb, joints, got, may_open)
    shells, lies = lay_shells(glb, joints, packs[0], racks, sheet['shared']); count |= shells
    parts, cards = entries(say(packs, got, named, shells, said), game, years)
    moves = moving(packs, joints, game)
    files = {'inside.glb': glb.bytes(), 'inside.ron': own_file(better, lies, moves).encode(), 'words.ron': words_file(parts, cards).encode()}
    if (size := len(files['inside.glb'])) > MOST: BAD.append(f'the model has {size} bytes, over {MOST}')

    print('# nodes', len(count), 'triangles', sum(count.values()), 'MB', round(size / 1e6, 2), 'places', [*map(len, lies)], 'joints', len(joints.index))
    print('# most triangles', sorted(count.items(), key=lambda q: -q[1])[:12]); print('# replaced', better); print('# parts', len(parts), 'cards', len(cards), 'figures', said)
    for n in NOTE: print('#', n)
    if BAD: print('\n'.join(['FAULTS', *BAD])); sys.exit(1)
    out = pathlib.Path(out); out.mkdir(parents=True, exist_ok=True)
    for name, data in files.items(): (out / f'{tank}.{name}').write_bytes(data)
    print('WROTE', out)
main()
