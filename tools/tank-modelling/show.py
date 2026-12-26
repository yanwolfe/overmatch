"""Pictures that check a model, and the working file for the owner's eye and hands.

    bl.sh show.py pictures --body hull.blend:Tank [--over scan_a,bow_plate] [--views side,front] --settings S.toml --sources DIR --out DIR
    bl.sh show.py workbench [--body hull.blend:Tank] --settings S.toml --sources DIR --out DIR

pictures   the body alone, then with every source and every drawing laid over it from the same camera (OUT/shots). `--over none` = alone.
           The body is a collection of a .blend file, which is only read, or the name of a source.
workbench  OUT/workbench.blend, for work by hand: our body in `Ours`, every source at true size, the drawings standing in place, the written
           sizes as lines. Refuses to replace one that is there: it may hold hand work.
Sources stand roof on roof with the body, so their wheels float by as much as the real tank's springs have sagged.

`measure.py import` and `frame` come first. Labels need ImageMagick's `magick`.
"""
import subprocess, sys
from pathlib import Path
sys.dont_write_bytecode = True; HERE = Path(__file__).resolve().parent; sys.path.insert(0, str(HERE))
from tanklib import *

SIZE = (2400, 1500); BODY, OTHER, INK = (.30, .48, .78), (.93, .55, .15), '#cc007a'
FONT = next(p / 'assets/fonts/BarlowCondensed-Regular.ttf' for p in HERE.parents if (p / 'assets/fonts').is_dir())
hexed = lambda c: '#' + ''.join(f'{round(255 * v):02x}' for v in c)


def label(path, title, note, keys=()):
    a = ['magick', str(path), '-font', str(FONT), '-undercolor', '#eef1f5cc', '-gravity', 'NorthWest', '-fill', '#111', '-pointsize', '52', '-annotate', '+50+30', title, '-pointsize', '34', '-fill', '#444', '-gravity', 'SouthWest', '-annotate', '+50+20', note.replace('%', '%%'), '-gravity', 'NorthWest']; x = 50
    for c, text in keys: a += ['-fill', c, '-draw', f'rectangle {x},108 {x + 44},138', '-fill', '#222', '-annotate', f'+{x + 58}+100', text]; x += 130 + 15 * len(text)
    subprocess.run(a + [str(path)], check=True)


def source(t, k, into, lift=0):
    """A source at true size, its hull level, without the holes its scanning program closed."""
    V, T, _, _ = t.placed(k, level=True); o = mesh(k, V, t.surface(k, V, T), OTHER, into); o.location.z = lift / 1000; return o


def do_pictures(t, a):
    clear(); s = bpy.context.scene; body = bpy.data.collections.new('Body'); s.collection.children.link(body); roof = t.s['roof']
    if a.body in t.sources: source(t, a.body, body); roof = t.pivot(a.body)[2] * 1000
    else: ours(a.body, body)
    bpy.context.view_layer.update(); P = np.array([o.matrix_world @ Vector(c) for o in body.all_objects if o.type == 'MESH' for c in o.bound_box]); lo, hi = P.min(0), P.max(0); c, d = (lo + hi) / 2, (hi - lo) * 1.15; r = SIZE[0] / SIZE[1]; far = max(d[1], d[0] * r)
    V = dict(side=(c, (1, 0, 0), d[1]), side_left=(c, (-1, 0, 0), d[1]), front=(c, (0, 1, 0), max(d[0], d[2] * r)), rear=(c, (0, -1, 0), max(d[0], d[2] * r)), top=(c, (0, 0, 1), far, (1, 0, 0)), three_quarter=(c, (.85, 1, .55), d[1]), rear_three_quarter=(c, (.85, -1, .65), d[1]))
    V |= {k: (np.array(v['at']) / 1000, v['from'], v['width'] / 1000, v.get('up', (0, 0, 1))) for k, v in t.s.get('views', {}).items()}; cams = {k: camera(k, *v) for k, v in V.items()}
    out = t.out / 'shots'; out.mkdir(exist_ok=True); over = [] if a.over == 'none' else a.over.split(',') if a.over else [k for k in t.others if k != a.body] + list(t.s.get('drawings', {})); only = a.views.split(',') if a.views else None; named = t.s['name']
    workbench(SIZE, 'OBJECT' if a.body in t.sources else 'MATERIAL')
    for k in only or V: f = out / f'body_{k}.png'; shot(cams[k], f); label(f, f'{named}: {k.replace("_", " ")}', '')
    for o in body.all_objects: o.color = (*BODY, 1)
    for k in over:
        if k in t.sources:                                        # both solid: each colour shows where that surface is the outer one
            lift = roof - t.pivot(k)[2] * 1000; o = source(t, k, None, lift); workbench(SIZE)
            for v in only or ('side', 'front', 'top', 'three_quarter'): f = out / f'over_{k}_{v}.png'; shot(cams[v], f); label(f, f'{named} with {k} over it: {v.replace("_", " ")}', f'{k} is moved {lift:+.0f} mm, roof on roof: tanks sag differently on their springs, so its wheels show off by that much.', ((hexed(BODY), 'ours is the outer surface'), (hexed(OTHER), f'{k} is the outer surface')))
            bpy.data.objects.remove(o)
        else:                                                     # the sheet's ink alone, from the same camera, then put on top
            D = Drawing(t, k); f = out / f'over_{k}.png'; ink = t.out / 'ink.png'; workbench(SIZE, 'MATERIAL'); cam = cams[D.s['view']]; shot(cam, f); im = D.picture(t.out / 'drawings'); w, h = (v * D.mm / 2000 for v in D.size)
            me = bpy.data.meshes.new(k); me.from_pydata([D.matrix() @ Vector(p) for p in ((-w, -h, 0), (w, -h, 0), (w, h, 0), (-w, h, 0))], [], [(0, 1, 2, 3)]); uv = me.uv_layers.new()
            for i, q in enumerate(((0, 0), (1, 0), (1, 1), (0, 1))): uv.data[i].uv = q
            m = bpy.data.materials.new(k); n = m.node_tree.nodes.new('ShaderNodeTexImage'); n.image = im; m.node_tree.nodes.active = n; m.node_tree.links.new(n.outputs[0], m.node_tree.nodes['Principled BSDF'].inputs['Base Color']); me.materials.append(m); o = bpy.data.objects.new(k, me); s.collection.objects.link(o)
            body.hide_render = True; workbench(SIZE, 'TEXTURE', flat=True); shot(cam, ink); body.hide_render = False; bpy.data.objects.remove(o); subprocess.run(['magick', str(f), str(ink), '-composite', str(f)], check=True); ink.unlink()
            label(f, f'{named} with the drawing {k} on it', f'Scale {D.mm} mm a pixel.', (('#8a8a85', 'ours'), (INK, 'drawing')))
    print('#', len(list(out.iterdir())), 'pictures in', out.name)


def do_workbench(t, a):
    f = t.out / 'workbench.blend'; assert not f.exists(), 'there is a workbench already, perhaps with hand work in it: move it away first'
    clear(); s = bpy.context.scene; s.unit_settings.system = 'METRIC'; s.unit_settings.scale_length = 1; mm = lambda p: [v / 1000 for v in p]
    def coll(name): c = bpy.data.collections.new(name); s.collection.children.link(c); return c
    c = coll('Ours')
    if a.body: ours(a.body, c)
    for k in t.others: c = coll(k); o = source(t, k, c, t.s['roof'] - t.pivot(k)[2] * 1000); o.color = (*t.sources[k]['colour'], 1); o.hide_select = True; o['page'] = t.sources[k]['page']
    c = coll('Drawings')
    for k in t.s.get('drawings', {}):
        D = Drawing(t, k); im = D.picture(t.out / 'drawings'); o = bpy.data.objects.new(k, None); c.objects.link(o); o.empty_display_type = 'IMAGE'; o.data = im; o.empty_display_size = max(D.size) * D.mm / 1000; o.matrix_world = D.matrix(); o.empty_image_depth = 'FRONT'; o.use_empty_image_alpha = True; o.show_empty_image_only_axis_aligned = D.s['view'] in ('side', 'side_left', 'front', 'rear', 'top'); o.hide_select = True
    c = coll('Ruler')
    def line(name, pts, closed=False):
        cu = bpy.data.curves.new(name, 'CURVE'); cu.dimensions = '3D'; cu.bevel_depth = .0035; cu.bevel_resolution = 0; p = cu.splines.new('POLY'); p.points.add(len(pts) - 1); p.use_cyclic_u = closed
        for q, r in zip(p.points, pts): q.co = (*mm(r), 1)
        o = bpy.data.objects.new(name, cu); o.color = (.05, .75, .15, 1); o.show_in_front = True; o.hide_select = True; c.objects.link(o)
    turn = [i * math.pi / 36 for i in range(72)]; R, z, far = t.radius * 1000, (t.ground + t.radius) * 1000, t.length * 900; roof, (rx, ry) = t.s['roof'], t.s['ring']
    line('Ground', [(-far / 2, -far, 0), (far / 2, -far, 0), (far / 2, far, 0), (-far / 2, far, 0)], True); line('Centre_line', [(0, -far, 0), (0, far, 0)]); line('Turret_axis', [(rx, ry, 0), (rx, ry, roof + 1200)]); line('Hull_roof', [(-far / 4, ry, roof), (far / 4, ry, roof)])
    for i, y in enumerate(t.axles * 1000):
        for sd in (-1, 1): line(f'Wheel_{"L" if sd < 0 else "R"}_{i}', [(sd * t.face[i, 1] * 1000, y + R * math.cos(q), z + R * math.sin(q)) for q in turn], True)
    bpy.data.orphans_purge(do_recursive=True); bpy.ops.wm.save_as_mainfile(filepath=str(f), compress=True); print('#', f.name, f.stat().st_size // 2 ** 20, 'MB,', len(s.objects), 'objects')


def options(p): p.add_argument('command', choices=('pictures', 'workbench')); p.add_argument('--body'); p.add_argument('--over'); p.add_argument('--views')


a = arguments(options); {'pictures': do_pictures, 'workbench': do_workbench}[a.command](Tank(a), a)
