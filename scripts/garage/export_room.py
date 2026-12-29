"""The room for the game, from a copy of br2's scene: room.glb, light.ktx2, curve.ktx2, baked.ron, cc.txt.

bl.sh export_room.py <work folder> <out> <stage>, from the copies export.sh leaves in the work folder

Five stages, each a few minutes and one after the other, so Blender's queue is never held long:
  shape    sort every object by the lists in parts.py; simplify, move and cut; stop on what would spoil the view;
           models onto one picture; stains into vertex colours; unwrap. Leaves bake.blend and shape.npz
  bounce   the live lamps' bounce
  whole    the other lamps, the yard's two among them, and the night
  stand    what a tank on the stand gets from all of it
  write    the files, with the yard's ground and numbers from yard_bake.py
The scene is never saved.
"""
import bmesh, bpy, hashlib, itertools, json, math, os, random, subprocess, sys, time
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
import curve, ktx2, parts, room  # noqa: E402

WORK, OUT, STAGE = [os.path.abspath(a) if "/" in a else a for a in sys.argv[sys.argv.index("--") + 1:]]
SCENE, PACKS, CREDITS = (os.path.join(WORK, p) for p in ("art/room-2.blend", "packs", "art/credits.txt"))
GROUPS = {g: parts.GROUPS[g] for g in parts.SHIPS}
SPEC = room.load()
MADE = ("room.glb", "light.ktx2", "curve.ktx2", "yard.ktx2", "night.ktx2", "rain.ktx2")

# Resolution: the most that fits the room's share of graphics memory; `unwrap` prints the centimetres a texel.
LIGHT = 1536
# Resolution: rays a texel; the denoiser takes the grain, and 32 already looked clean.
LIGHT_SAMPLES = 64
# Resolution: the models' colour; their relief and shine are half this. The building has one model, the hanging lamp.
PICTURE = 2048 if "furniture" in GROUPS else 512
# Resolution: tries per corner that average a stain over its neighbourhood instead of picking one grain.
STAIN_TRIES = 32

D = bpy.data
T0 = time.time()


def say(*a):
    print(f"[{time.time() - T0:6.1f}s]", *a, flush=True)


TROUBLE = []       # what spoils the view: said together, so one run shows all of it


def stop(*lines):
    print("\nEXPORT STOPPED\n  " + "\n  ".join(lines), flush=True)
    sys.exit(4)


# ---------------------------------------------------------------- what goes out
def sort_objects():
    """Every object that draws or shines is named: out in a group, or left behind. Returns (name, group) in list order."""
    left = {o.name for c in parts.LEFT_OUT_COLLECTIONS for o in D.collections[c].all_objects} | set(parts.LEFT_OUT)
    listed = {n: g for g, names in parts.GROUPS.items() for n in names}
    lamps = {l["name"] + " light" for l in SPEC["lamps"]}
    strangers = [f"{o.name} ({o.type.lower()})" for o in D.objects
                 if o.type not in ("CAMERA", "LIGHT_PROBE", "EMPTY") and o.name not in left and o.name not in listed and o.name not in lamps]
    if strangers:
        stop("not on any list: " + ", ".join(sorted(strangers)),
             "name each in parts.py, under BUILDING, FURNITURE or LEFT_OUT; a lamp in room.ron")
    gone = [n for n in [*listed, *lamps, *parts.LEFT_OUT] if n not in D.objects]
    if gone:
        stop("listed, but not in the scene: " + ", ".join(gone), "take the name out of parts.py or room.ron, or rename it there")
    out = [(n, g) for g, names in GROUPS.items() for n in names]
    if lost := [n for n, _ in out if sum(n in names for names in parts.SIDES.values()) != 1]:
        stop("on no side of the hall, or on two: " + ", ".join(lost), "name each once in parts.SIDES: where it hangs or stands")
    return out


def blinds():
    """The boards of parts.BLINDS, into the scene."""
    m = D.materials.new("Blind")
    m.use_nodes = True
    next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED").inputs["Base Color"].default_value = (.004, .004, .004, 1)
    for name, corners in parts.BLINDS.items():
        me = D.meshes.new(name)
        me.from_pydata(corners, [], [(0, 1, 2, 3)])
        me.uv_layers.new(name="UVMap")
        me.materials.append(m)
        put(me)
    bpy.context.view_layer.update()


def moves():
    """How far each lamp's body goes from its place in the scene: it follows its lamp."""
    out = {}
    for l in SPEC["lamps"]:
        far = Vector(l["place"]) - D.objects[l["name"] + " light"].matrix_world.translation
        for n in (l["name"], l["name"] + " head", l["name"] + " flex"):
            if n in D.objects and far.length > .011:        # the scene's places are written here to the centimetre
                out[n] = far
    return out


def credits():
    """{pack or model: its line}, from br2's list."""
    out = {}
    for line in open(CREDITS, encoding="utf-8"):
        if "polyhaven.com/a/" in line and "(" in line:
            out[line.split("(")[1].split(")")[0]] = line.strip()
    return out


def owner(name, known):
    return max((k for k in known if name.lower().startswith(k.lower())), key=len, default=None)


def check_credits(objects, known):
    """Every download in what goes out: pictures by file, models by mesh."""
    bad, used = [], set()
    for o in objects:
        used |= {owner(o.data.name, known)} - {None}
        for m in {s.material for s in o.material_slots if s.material}:
            for n in (m.node_tree.nodes if m.node_tree else ()):
                if n.type == "TEX_IMAGE" and n.image and not owner(n.image.name, known):
                    bad.append(f"{n.image.name}, worn by {o.name}")
    if bad:
        stop("a download nobody is credited for: " + "; ".join(sorted(set(bad))),
             f"add its line (name, author, page, licence) to {CREDITS}, or take the object off the list")
    return used


# ---------------------------------------------------------------- shapes
def simplified(name, me, model):
    """The mesh once for all its copies, in its own axes, with the triangles parts.py wants."""
    b = bmesh.new()
    b.from_mesh(me)
    bmesh.ops.remove_doubles(b, verts=b.verts, dist=1e-5)
    b.to_mesh(me)
    b.free()
    if model:       # a model's stored normals fit its full shape only
        if "custom_normal" in me.attributes:
            me.attributes.remove(me.attributes["custom_normal"])
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.calc_loop_triangles()
    n, want = len(me.loop_triangles), parts.SIMPLER.get(name)
    if want and want < n:
        o = D.objects.new("simpler", me)
        bpy.context.scene.collection.objects.link(o)
        d = o.modifiers.new("d", "DECIMATE")
        d.ratio, d.use_collapse_triangulate = want / n, True
        out = D.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        D.objects.remove(o)
        me = out
    if model:
        me.set_sharp_from_angle(angle=math.radians(42))
    return me


def cut(me, name):
    """Clips what parts.py cuts away, and cuts faces that carry stains along a grid shared by all."""
    b = bmesh.new()
    b.from_mesh(me)
    all_of = lambda faces: list({*faces, *(e for f in faces for e in f.edges), *(v for f in faces for v in f.verts)})
    for axis, lo, hi in parts.CUT_AWAY.get(name, ()):
        no = [0, 0, 0]
        no[axis] = 1
        for at, inner in ((lo, True), (hi, False)):
            co = [0, 0, 0]
            co[axis] = at
            bmesh.ops.bisect_plane(b, geom=all_of(b.faces), plane_co=co, plane_no=no, clear_inner=inner, clear_outer=not inner)
    for slot, m in enumerate(me.materials):
        step = parts.CUTS.get(m.name) if m else None
        if not step or not any(f.material_index == slot for f in b.faces):
            continue
        for axis in range(3):
            own = [v.co[axis] for f in b.faces if f.material_index == slot for v in f.verts]
            no = [0, 0, 0]
            no[axis] = 1
            for k in range(math.floor(min(own) / step) + 1, math.ceil(max(own) / step)):
                co = [0, 0, 0]
                co[axis] = k * step
                bmesh.ops.bisect_plane(b, geom=all_of([f for f in b.faces if f.material_index == slot]), plane_co=co, plane_no=no, dist=1e-4)
    bmesh.ops.triangulate(b, faces=b.faces)
    b.to_mesh(me)
    b.free()


# Where the boards of dark_planks begin, from the picture's top, and how much of one is clear of its neighbour's shadow.
# Measured on the shipped picture: eight boards of .25 m lie along U; the ones with a joint are passed over.
BOARDS, CLEAR = (.043, .172, .301, .547, .801), .10


def plank_uv(me, uv, is_wood, seed):
    """br2's boards run along V in metres; the game's pack runs them along U, two metres to a repeat."""
    r = random.Random(seed)
    for p in me.polygons:
        if not is_wood[p.material_index]:
            continue
        k = list(p.loop_indices)
        across, along = uv[k, 0] / 2, uv[k, 1] / 2
        wide = np.ptp(across)
        if wide < .3:       # one piece of timber: inside one board; a sheet of boards keeps them all
            across = r.choice(BOARDS) + (across - across.min()) * min(1, CLEAR / max(wide, 1e-6))
            along = along + r.random()
        uv[k, 0], uv[k, 1] = along, 1 - across


class Heap:
    """All triangles, one row each: corners' places, normals, uvs; its object, material and draw."""

    def __init__(s):
        s.co, s.tri, s.nor, s.uv, s.obj, s.mat, s.local = [], [], [], [], [], [], []
        s.names, s.mats, s.verts = [], [], 0

    def add(s, name, me, world, unmoved):
        """me: triangles, in the object's own axes after `world` has been taken off again for the stains."""
        n, t = len(me.vertices), len(me.polygons)
        co = np.empty(n * 3, np.float32)
        me.vertices.foreach_get("co", co)
        co = co.reshape(-1, 3)
        tri = np.empty(t * 3, np.int32)
        me.loops.foreach_get("vertex_index", tri)
        nor = np.empty(t * 9, np.float32)
        me.corner_normals.foreach_get("vector", nor)
        uv = np.empty(t * 6, np.float32)
        me.uv_layers[0].data.foreach_get("uv", uv)
        mi = np.empty(t, np.int32)
        me.polygons.foreach_get("material_index", mi)
        for m in me.materials:
            if m.name not in s.mats:
                s.mats.append(m.name)
        back = np.array(unmoved.inverted())
        s.co.append(co)
        s.tri.append(tri.reshape(-1, 3) + s.verts)
        s.nor.append(nor.reshape(-1, 3, 3))
        s.uv.append(uv.reshape(-1, 3, 2))
        s.obj.append(np.full(t, len(s.names)))
        s.mat.append(np.array([s.mats.index(m.name) for m in me.materials])[mi])
        s.local.append(((co - world) @ back[:3, :3].T + back[:3, 3])[tri].reshape(-1, 3, 3))
        s.names.append(name)
        s.verts += n

    def close(s, whole=True):
        for k in ("co", "tri", "nor", "uv", "obj", "mat", "local"):
            setattr(s, k, np.concatenate(getattr(s, k)))
        t = np.sort(s.tri, 1)       # simplifying leaves triangles collapsed or lying twice; glTF refuses both
        once = np.zeros(len(t), bool)
        once[np.unique(t, axis=0, return_index=True)[1]] = True
        once &= (t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2])
        if whole:
            for k in ("tri", "nor", "uv", "obj", "mat", "local"):
                setattr(s, k, getattr(s, k)[once])


def gather(todo, known):
    """Every listed object, simplified, moved and cut, in one heap. Models' uvs come from `picture_uv`."""
    heap, far, once, shared = Heap(), moves(), {}, {}
    dg = bpy.context.evaluated_depsgraph_get()
    models = {}
    for name, _ in todo:
        o = D.objects[name]
        key = o.data.name
        if key not in once:
            model = key in known
            once[key] = simplified(key, D.meshes.new_from_object(o.evaluated_get(dg)), model)
            if model:
                models[key] = once[key]
    bare = sorted({f"{m.name} of {n}" for n, _ in todo if D.objects[n].data.name not in models
                   for m in once[D.objects[n].data.name].materials if m.name not in parts.WEARS})
    if bare:
        stop("materials that wear nothing in the game: " + "; ".join(bare), "say what each wears in parts.WEARS")
    if models:
        lay_out(models)
    for i, (name, _) in enumerate(todo):
        o = D.objects[name]
        me = once[o.data.name].copy()
        mats = [m.name for m in me.materials]
        packed = [parts.WEARS.get(m) for m in mats]
        uv = np.empty(len(me.loops) * 2, np.float32)
        me.uv_layers[0].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 2)
        slot = np.empty(len(me.polygons), np.int32)
        me.polygons.foreach_get("material_index", slot)
        per_loop = np.repeat(slot, [p.loop_total for p in me.polygons])
        plank_uv(me, uv, [p == "dark_planks" for p in packed], i)
        for k, p in enumerate(packed):
            on = per_loop == k
            if p == "concrete_floor_damaged_01":        # br2 lays it by place, not by uv
                at = np.array([me.vertices[v].co[:2] for v in np.array([l.vertex_index for l in me.loops])[on]])
                uv[on] = at / parts.PACKS[p][1]
            elif p in parts.PACKS and p != "dark_planks":
                uv[on] /= parts.PACKS[p][1]
        me.uv_layers[0].data.foreach_set("uv", uv.ravel())
        shift = far.get(name, Vector())
        me.transform(o.matrix_world)
        me.transform(Matrix.Translation(shift))
        if o.matrix_world.determinant() < 0:
            me.flip_normals()
        cut(me, name)
        me.update()
        heap.add(name, me, np.array(shift, np.float32), o.matrix_world)
        D.meshes.remove(me)
    heap.close()
    heap.side = sides(heap)
    for n, v in far.items():
        say(f"moved {n} by", tuple(round(c, 2) for c in v))
    return heap, models


SLOPES = ("left-slope", "right-slope")


def over_slope(at, slope):
    """How far each place is over the slope's underside, straight up, in metres."""
    (x0, x1), (low, high), at = SPEC["hall"]["x"], SPEC["hall"]["slopes"], np.asarray(at)
    inward = at[..., 0] - x0 if slope == "left-slope" else x1 - at[..., 0]
    return at[..., 2] - low - (high - low) * inward / ((x1 - x0) / 2)


def loose(tri):
    """For each triangle a number shared by all it hangs together with."""
    low = np.arange(tri.max() + 1)
    while True:
        was = low.copy()
        np.minimum.at(low, tri.ravel(), np.repeat(low[tri].min(1), 3))
        if (low == was).all():
            return low[tri[:, 0]]


def sides(heap):
    """The side of parts.SIDES each triangle hangs or stands on."""
    out = np.array([parts.side(n) for n in heap.names], object)[heap.obj]
    for i in [i for i, n in enumerate(heap.names) if n in parts.TIMBER]:
        rows = np.nonzero(heap.obj == i)[0]
        piece = loose(heap.tri[rows])
        for p in np.unique(piece):
            on = rows[piece == p]
            out[on] = next((s for s in SLOPES if over_slope(heap.co[heap.tri[on]], s).min() > -.002), out[on[0]])
    return out


# ---------------------------------------------------------------- what the eye sees
def sides_drawn(eye):
    """The sides of the hall the game draws for an eye there: `Side::drawn` in src/garage/building.rs."""
    (x0, x1), (y0, y1) = SPEC["hall"]["x"], SPEC["hall"]["y"]
    x, y, z = eye
    drawn = {"floor": True, "left": x > x0, "right": x < x1, "front": y > y0, "back": y < y1, "ties": z < SPEC["hall"]["ties"],
             **{s: over_slope(eye, s) < 0 for s in SLOPES}}
    return frozenset(s for s, on in drawn.items() if on)


def hall_eyes(step):
    """Places all through the hall, up to `step` metres apart."""
    low, high = SPEC["view"]["lowest"], SPEC["hall"]["slopes"][1]
    axis = lambda a, b: np.linspace(a, b, math.ceil((b - a) / step) + 1)
    clear = .05     # of the walls: the game draws nothing nearer to the eye
    (x0, x1), (y0, y1) = SPEC["hall"]["x"], SPEC["hall"]["y"]
    all_of = itertools.product(axis(x0 + clear, x1 - clear), axis(y0 + clear, y1 - clear), axis(low, high - clear))
    return [Vector(p) for p in all_of if max(over_slope(p, s) for s in SLOPES) < -clear]


def eyes():
    """Places the player can look from: in the hall, and round it as far as the eye goes."""
    about, far, low = Vector(SPEC["view"]["looks_at"]), SPEC["view"]["farthest"], SPEC["view"]["lowest"]
    out = hall_eyes(1.8)
    for off in (far * .6, far):
        for over in (0, .35, .8, 1.3):
            for k in range(16):
                a = math.tau * k / 16
                e = about + off * Vector((math.cos(a) * math.cos(over), math.sin(a) * math.cos(over), math.sin(over)))
                e.z = max(e.z, low)
                out.append(e)
    return out


def tree_of(heap, rows=slice(None)):
    return BVHTree.FromPolygons(heap.co.tolist(), heap.tri[rows].tolist(), all_triangles=True)


def seen(heap):
    """Which triangles any eye, or a live lamp, can see. One seen only from behind was wound the wrong way
    and is turned, so its light is baked on the side that shows. What nothing sees stays in the bake, only not in the
    file."""
    a, b, c = (heap.co[heap.tri[:, k]] for k in range(3))
    n = np.cross(b - a, c - a)
    area = np.linalg.norm(n, axis=1) / 2
    n /= np.maximum(area[:, None] * 2, 1e-12)
    by = {}
    for e in eyes():
        by.setdefault(sides_drawn(e), []).append(e)
    by[frozenset(parts.SIDES)] += [Vector(l["place"]) for l in SPEC["lamps"] if l["live"]]
    few = [(1 / 3, 1 / 3, 1 / 3), (.9, .05, .05), (.05, .9, .05), (.05, .05, .9)]
    many = few + [(.5, .5, 0), (0, .5, .5), (.5, 0, .5), (.6, .2, .2), (.2, .6, .2), (.2, .2, .6)]
    front, back = np.zeros(len(a), bool), np.zeros(len(a), bool)
    for drawn, look in by.items():
        rows = np.nonzero(np.isin(heap.side, list(drawn)) & (area > 1e-9))[0]
        tree = tree_of(heap, rows)
        random.Random(5).shuffle(look)
        places = np.array([tuple(e) for e in look])
        for k, t in enumerate(rows):
            off = (places - a[t]) @ n[t]
            for found, facing in ((front, off > 1e-4), (back, off < -1e-4)):
                if found[t]:
                    continue
                for i in np.nonzero(facing)[0]:
                    for u, v, w in many if area[t] > .004 else few:
                        d = Vector(a[t] * u + b[t] * v + c[t] * w) - look[i]
                        far = d.length
                        hit = tree.ray_cast(look[i], d / far, far + .01)
                        if hit[2] in (None, k) or hit[3] > far - 2e-4:
                            found[t] = True
                            break
                    if found[t]:
                        break
        say(f"{len(look)} eyes that see {', '.join(sorted(drawn))}: {int((front | back).sum())} triangles so far")
    turned = back & ~front
    for k in ("tri", "nor", "uv", "local"):
        v = getattr(heap, k)
        v[turned] = (-v if k == "nor" else v)[turned][:, ::-1]
    say(f"{int(turned.sum())} triangles were wound inside out")
    return front | back


OPENINGS = ("Window ", "Crew door", "Back door", "Blind ")       # what stands in a wall's holes, with the crew door's lamp


def check_hall(heap):
    """`hall` in room.ron ends where a wall, with its piers and lintel, a slope of the roof and the tie beams stand nearest to the
    tank. An eye nearer to the wall than that would be behind a pier the game still draws."""
    for side, axis, end, nearest in (("left", 0, 0, max), ("right", 0, 1, min), ("front", 1, 0, max), ("back", 1, 1, min)):
        walls = [i for i, n in enumerate(heap.names) if n in parts.SIDES[side] and not n.startswith(OPENINGS)]
        face, told = nearest(heap.co[heap.tri[np.isin(heap.obj, walls)], axis].ravel()), SPEC["hall"]["xy"[axis]][end]
        if abs(face - told) > .002:
            TROUBLE.append(f"hall.{'xy'[axis]} in room.ron says {told} for the {side} wall, whose nearest face is at {face:.3f}")
    x0, x1 = SPEC["hall"]["x"]
    for side in SLOPES:     # by the wall and by the ridge: a slope of another pitch may still touch it at one end
        at = heap.co[heap.tri[heap.side == side]].reshape(-1, 3)
        by_wall = np.abs(at[:, 0] - (x0 + x1) / 2) > (x1 - x0) / 4
        for half, on in (("wall", by_wall), ("ridge", ~by_wall)):
            if abs(off := over_slope(at[on], side).min()) > .002:
                TROUBLE.append(f"hall.slopes in room.ron is {off:.3f} m under the {side}'s nearest face by the {half}")
    timber = np.isin(heap.obj, [i for i, n in enumerate(heap.names) if n in parts.TIMBER]) & (heap.side == "ties")
    face, told = heap.co[heap.tri[timber], 2].min(), SPEC["hall"]["ties"]
    if abs(face - told) > .002:
        TROUBLE.append(f"hall.ties in room.ron says {told}, and the lowest timber on no slope is at {face:.3f}")


def check_sightlines(heap):
    """Each look that leaves the hall leaves by the doorway and lands on the yard."""
    trees, yard = {}, SPEC["yard"]
    (x0, x1, top), skirt = yard["doorway"], yard["skirt"]
    looks = 3000
    level = 1 - 2 * (np.arange(looks) + .5) / looks         # a spiral from straight up to straight down
    turn, out = np.arange(looks) * math.pi * (3 - math.sqrt(5)), np.sqrt(1 - level ** 2)
    ways = [Vector(w) for w in np.stack([out * np.cos(turn), out * np.sin(turn), level], 1)]
    holes, short, out_of, eyes_there = {}, {}, 0, hall_eyes(1.2)
    for e in eyes_there:
        drawn = sides_drawn(e)
        if drawn not in trees:
            trees[drawn] = tree_of(heap, np.isin(heap.side, list(drawn)))
        tree = trees[drawn]
        for d in ways:
            if tree.ray_cast(e, d)[0] is not None:
                continue
            g = e + d * (-e.z / d.z) if d.z < 0 else None
            if g is not None and 0 <= g.y <= -yard["near"] and yard["left"][0] <= g.x <= yard["right"][0]:
                continue        # the mud on the sill
            p = e + d * (-e.y / d.y) if d.y < 0 else None
            if p is None or not (x0 <= p.x <= x1 and -.03 <= p.z <= top + .02):
                holes.setdefault(tuple(round(c, 1) for c in e), d)
                continue
            out_of += 1
            q = e + d * (-(yard["far"] + e.y) / d.y)
            if q.z > skirt or abs(q.x) > skirt:
                short.setdefault(tuple(round(c, 1) for c in q), e)
    show = lambda found: [f"  {k} and {v}" for k, v in [(k, tuple(round(c, 2) for c in v)) for k, v in found.items()][:12]]
    if holes:
        TROUBLE.extend((f"{len(holes)} of {len(eyes_there)} places in the hall look out through a hole; the eye and its look:", *show(holes),
             "a wall, pane or roof is missing: put it on parts.BUILDING, or narrow parts.CUT_AWAY"))
    if short:
        TROUBLE.extend((f"{len(short)} looks through the doorway go over or beside the yard; where, and the eye:", *show(short),
             "widen `yard.skirt` in room.ron"))
    say("sightlines:", out_of, "looks leave by the doorway,", len(short), "of them miss the yard")


def free_room(heap):
    """`stand` in room.ron: how far a box round the tank's place grows, 5 cm at a time, before it meets something; then the
    strip a gun needs, a metre wide, from the box out through the doorway."""
    tree, (cx, cy) = tree_of(heap), SPEC["place"]

    def meets(w, ahead, astern, low, high):      # the tank faces the doorway
        box = [(cx + a * w, y, z) for a in (-1, 1) for y in (cy - ahead, cy + astern) for z in (low, high)]
        hit = tree.overlap(BVHTree.FromPolygons(box, [(0, 1, 3, 2), (4, 5, 7, 6), (0, 1, 5, 4), (2, 3, 7, 6), (0, 2, 6, 4), (1, 3, 7, 5)]))
        return heap.names[heap.obj[hit[0][0]]] if hit else None
    far, by = {"half_width": .5, "ahead": .5, "astern": .5, "height": .6}, {}
    while len(by) < 4:
        for k in [k for k in far if k not in by]:
            far[k] += .05
            by |= {k: n} if (n := meets(far["half_width"], far["ahead"], far["astern"], .15, far["height"])) else {}
            far[k] -= .05 * (k in by)
    say("free round the stand:", {k: f"{far[k]:.2f} m, then {by[k]}" for k in far})
    gun = far["ahead"]
    while gun < cy + .5 and not meets(.5, gun + .05, 0, 1.2, 3.0):
        gun += .05
    say(f"free for the gun: {gun:.2f} m toward the doorway, whose plane is {cy:.2f} m away")


# ---------------------------------------------------------------- one mesh of a heap's rows
def mesh_of(heap, rows, name, materials, slot):
    """materials: Blender materials; slot: each row's index among them."""
    used, tri = np.unique(heap.tri[rows], return_inverse=True)
    me = D.meshes.new(name)
    me.vertices.add(len(used))
    me.vertices.foreach_set("co", heap.co[used].ravel())
    me.loops.add(len(rows) * 3)
    me.loops.foreach_set("vertex_index", tri.reshape(-1).astype(np.int32))
    me.polygons.add(len(rows))
    me.polygons.foreach_set("loop_start", np.arange(0, len(rows) * 3, 3, dtype=np.int32))
    for m in materials:
        me.materials.append(m)
    me.polygons.foreach_set("material_index", slot.astype(np.int32))
    me.polygons.foreach_set("use_smooth", [True] * len(rows))
    me.update(calc_edges=True)
    me.normals_split_custom_set(heap.nor[rows].reshape(-1, 3))
    return me


def put(me):
    o = D.objects.new(me.name, me)
    bpy.context.scene.collection.objects.link(o)
    return o


def uv_layer(me, name, uv):
    me.uv_layers.new(name=name).data.foreach_set("uv", uv.astype(np.float32).ravel())


def paint(me, colour):
    """Linear vertex colours, one a corner."""
    c = me.color_attributes.new("Color", "FLOAT_COLOR", "CORNER")
    c.data.foreach_set("color", np.dstack([colour, np.ones((len(colour), 3))]).astype(np.float32).ravel())
    me.color_attributes.active_color = c


def only(o):
    for q in bpy.context.view_layer.objects:
        q.select_set(q == o)
    bpy.context.view_layer.objects.active = o


def bake_into(o, images, kind, **how):
    """images: one, for every material of o."""
    for m in o.data.materials:
        t = m.node_tree
        n = t.nodes.get("bake here") or t.nodes.new("ShaderNodeTexImage")
        n.name, n.image = "bake here", images
        t.nodes.active = n
    only(o)
    bpy.ops.object.bake(type=kind, **how)
    a = np.empty(images.size[0] * images.size[1] * 4, np.float32)
    images.pixels.foreach_get(a)
    return a.reshape(images.size[1], images.size[0], 4)[..., :3].copy()


def linear_picture(size, name="bake"):
    i = D.images.new(name, *size, float_buffer=True)
    i.colorspace_settings.name = "Linear Rec.709"
    return i


# ---------------------------------------------------------------- downloaded models on one picture
def lay_out(models):
    """Gives every model's mesh its place on the shared picture as its first uv layer; the old uvs go second."""
    names = list(models)
    counts = [len(models[n].loops) for n in names]
    whole = Heap()
    for n in names:
        me = models[n]
        me.calc_loop_triangles()
        b = bmesh.new()
        b.from_mesh(me)
        bmesh.ops.triangulate(b, faces=b.faces)
        b.to_mesh(me)
        b.free()
        whole.add(n, me, np.zeros(3, np.float32), Matrix())
    whole.close(False)      # every corner stays: the uvs go back to the models by count
    mats = [D.materials[m] for m in whole.mats]
    me = mesh_of(whole, np.arange(len(whole.tri)), "models", mats, whole.mat)
    uv_layer(me, "from", whole.uv)
    uv_layer(me, "picture", whole.uv)
    o = put(me)
    me.uv_layers.active = me.uv_layers["picture"]
    only(o)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.uv.pack_islands(rotate=True, margin_method="FRACTION", margin=2.5 / PICTURE, shape_method="CONVEX")
    bpy.ops.object.mode_set(mode="OBJECT")
    uv = np.empty(len(me.loops) * 2, np.float32)
    me.uv_layers["picture"].data.foreach_get("uv", uv)
    at = 0
    for n in names:
        k = len(models[n].loops)
        models[n].uv_layers[0].data.foreach_set("uv", uv[at * 2:(at + k) * 2])
        at += k
    me["models"] = True
    say(len(names), "models on one picture,", len(whole.tri), "triangles before copies")


def paint_picture():
    """Colour, roughness and metalness, and relief of every model, as br2 tints them. Returns the pictures' files."""
    o = D.objects["models"]
    me = o.data
    scene = bpy.context.scene
    room.cycles(scene, 4)
    b = scene.render.bake
    b.margin, b.margin_type, b.use_clear = 8, "EXTEND", True
    me.uv_layers["picture"].active_render = False
    files = {}
    wires = []
    for m in me.materials:
        t = m.node_tree
        for n in t.nodes:       # the old pictures keep the old uvs
            if n.type == "TEX_IMAGE" and not n.inputs["Vector"].is_linked:
                u = t.nodes.new("ShaderNodeUVMap")
                u.uv_map = "from"
                t.links.new(u.outputs[0], n.inputs["Vector"])
            elif n.type == "UVMAP":
                n.uv_map = "from"
        for n in list(t.nodes):
            if n.type == "TEX_COORD" and n.outputs["UV"].is_linked:
                u = t.nodes.new("ShaderNodeUVMap")
                u.uv_map = "from"
                for l in list(n.outputs["UV"].links):
                    t.links.new(u.outputs[0], l.to_socket)
            if n.type == "NORMAL_MAP":
                n.uv_map = "from"
        p = next((n for n in t.nodes if n.type == "BSDF_PRINCIPLED"), None)
        out = next(n for n in t.nodes if n.type == "OUTPUT_MATERIAL")
        if p is None:
            continue
        em, mix = t.nodes.new("ShaderNodeEmission"), t.nodes.new("ShaderNodeCombineColor")
        value = lambda s, to: t.links.new(s.links[0].from_socket, to) if s.is_linked else setattr(to, "default_value", s.default_value)
        value(p.inputs["Roughness"], mix.inputs[1])
        value(p.inputs["Metallic"], mix.inputs[2])
        wires.append((t, p, out, em, mix, value))
    me.uv_layers.active = me.uv_layers["picture"]

    def shot(name, kind, data):
        img = linear_picture((PICTURE, PICTURE), name)
        a = bake_into(o, img, kind)
        D.images.remove(img)
        if data != "colour":
            a = (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2]) / 4
        if data == "colour":
            a = np.where(a <= .0031308, a * 12.92, 1.055 * np.maximum(a, 1e-9) ** (1 / 2.4) - .055)
        i = D.images.new(name, a.shape[1], a.shape[0])
        i.colorspace_settings.name = "sRGB" if data == "colour" else "Non-Color"
        i.pixels.foreach_set(np.dstack([np.clip(a, 0, 1), np.ones(a.shape[:2])]).astype(np.float32).ravel())
        i.filepath_raw, i.file_format = os.path.join(WORK, f"{name}.png"), "PNG"
        i.save()
        files[name] = i
    for t, p, out, em, mix, value in wires:
        value(p.inputs["Base Color"], em.inputs[0])
        t.links.new(em.outputs[0], out.inputs[0])
    shot("models_colour", "EMIT", "colour")
    for t, p, out, em, mix, value in wires:
        t.links.new(mix.outputs[0], em.inputs[0])
    shot("models_shine", "EMIT", "data")
    for t, p, out, em, mix, value in wires:
        t.links.new(p.outputs[0], out.inputs[0])
    b.normal_space = "TANGENT"
    shot("models_relief", "NORMAL", "data")
    D.objects.remove(o)
    say("models painted")
    return files


# ---------------------------------------------------------------- stains
def mean_of(image):
    a = np.empty(image.size[0] * image.size[1] * 4, np.float32)
    image.pixels.foreach_get(a)
    a = a.reshape(-1, 4)[:, :3]
    return (room.srgb_to_linear(a) if image.colorspace_settings.name == "sRGB" else a).mean(0)


def pack_picture(pack, kind):
    i = D.images.load(os.path.join(PACKS, f"{pack}_{kind}"), check_existing=True)
    i.colorspace_settings.name = "sRGB" if kind.startswith("diff") else "Non-Color"
    return i


def stains(heap):
    """br2's own node trees, asked at every corner with each pack's picture swapped for its mean: what is left is stain
    and tint. Averaged over the corner's neighbourhood. Linear colour, one a corner."""
    mats, means = [], {}
    for name in heap.mats:
        m = D.materials[name].copy()
        t = m.node_tree
        for n in list(t.nodes):
            if n.type == "TEX_IMAGE" and n.image:
                if n.image.name not in means:
                    means[n.image.name] = mean_of(n.image)
                c = t.nodes.new("ShaderNodeRGB")
                c.outputs[0].default_value = (*means[n.image.name], 1)
                for l in list(n.outputs[0].links):
                    t.links.new(c.outputs[0], l.to_socket)
            elif n.type == "TEX_COORD":
                a = t.nodes.new("ShaderNodeAttribute")
                a.attribute_name = "place"
                for l in list(n.outputs["Object"].links):
                    t.links.new(a.outputs["Vector"], l.to_socket)
        out = next(n for n in t.nodes if n.type == "OUTPUT_MATERIAL")
        p = next((n for n in t.nodes if n.type == "BSDF_PRINCIPLED"), None)
        if p:
            em = t.nodes.new("ShaderNodeEmission")
            s = p.inputs["Base Color"]
            if s.is_linked:
                t.links.new(s.links[0].from_socket, em.inputs[0])
            else:
                em.inputs[0].default_value = s.default_value
            t.links.new(em.outputs[0], out.inputs[0])
        mats.append(m)
    me = mesh_of(heap, np.arange(len(heap.tri)), "stains", mats, heap.mat)
    uv_layer(me, "UVMap", heap.uv)
    place = me.attributes.new("place", "FLOAT_VECTOR", "CORNER")
    me.color_attributes.new("stain", "FLOAT_COLOR", "CORNER")
    me.color_attributes.active_color = me.color_attributes["stain"]
    o = put(me)
    room.cycles(bpy.context.scene, 1)
    a, b, c = (heap.local[:, k] for k in range(3))
    flat = np.cross(b - a, c - a)
    flat /= np.maximum(np.linalg.norm(flat, axis=1), 1e-12)[:, None]
    reach = np.clip((np.linalg.norm(b - a, axis=1) + np.linalg.norm(c - b, axis=1) + np.linalg.norm(a - c, axis=1)) / 3, 0, .4) * .15
    rng, total = np.random.RandomState(3), np.zeros((len(heap.tri) * 3, 4))
    # one try per place, not per corner, or neighbours that share a corner would part there
    _, same = np.unique(np.round(heap.local.reshape(-1, 3), 3), axis=0, return_inverse=True)
    same = same.reshape(-1)
    for _ in range(STAIN_TRIES):
        r = rng.normal(0, 1, (same.max() + 1, 3))[same].reshape(-1, 3, 3)
        r = (r - (r * flat[:, None]).sum(-1, keepdims=True) * flat[:, None]) * reach[:, None, None]
        place.data.foreach_set("vector", (heap.local + r).astype(np.float32).ravel())
        me.update()
        only(o)
        bpy.ops.object.bake(type="EMIT", target="VERTEX_COLORS")
        got = np.empty(len(total) * 4, np.float32)
        me.color_attributes["stain"].data.foreach_get("color", got)
        total += got.reshape(-1, 4)
    D.objects.remove(o)
    say("stains read at", len(total), "corners")
    # corners that meet on one smooth face take one colour, or every triangle would show and nothing be shared
    key = np.column_stack([np.repeat(heap.obj, 3), np.repeat(heap.mat, 3), np.round(heap.local.reshape(-1, 3), 3) * 1000,
                           np.round(heap.nor.reshape(-1, 3), 1) * 10 + 0.0]).astype(np.int32)
    _, same = np.unique(key, axis=0, return_inverse=True)
    same, mean = same.reshape(-1), np.empty((same.max() + 1, 3))
    for k in range(3):
        mean[:, k] = np.bincount(same, total[:, k]) / np.bincount(same) / STAIN_TRIES
    return mean[same].reshape(-1, 3, 3)


# ---------------------------------------------------------------- what each draw wears
def worn(heap, known, colour):
    """Each row's game material, and its vertex colour under the material's gain: {material: gain} for the packs."""
    names = np.array([parts.WEARS.get(m, parts.PROPS) for m in heap.mats])[heap.mat]
    coals = names == "ember"        # only the coals that glow; the rest are dark lumps
    bright = colour.mean(1).max(1)
    dark = coals & (bright < .35 * bright[coals].max() if coals.any() else False)
    names[dark] = "matte"
    colour[dark] = (.02, .017, .015)
    gains = {}
    for pack in parts.PACKS:
        on = names == pack
        if on.any():
            c = colour[on] / mean_of(pack_picture(pack, "diff.png"))
            gains[pack] = float(c.max())
            colour[on] = c / gains[pack]
    colour[(names == parts.PROPS) | np.isin(names, parts.GLOWS)] = 1
    return names, np.clip(colour, 0, 1), gains


def game_material(name, gains, pictures, flat=False):
    """As room.glb carries it; with `flat` as the bake sees it: colour only, no shine, no glow."""
    m = D.materials.new(name)
    m.use_nodes, m.use_backface_culling = True, False       # double-sided: cans, chains and shades are bare shells
    t = m.node_tree
    p = next(n for n in t.nodes if n.type == "BSDF_PRINCIPLED")
    out = next(n for n in t.nodes if n.type == "OUTPUT_MATERIAL")
    rough, metal = parts.SURFACE.get(name, (.9, 0))
    p.inputs["Roughness"].default_value, p.inputs["Metallic"].default_value = rough, metal
    p.inputs["Base Color"].default_value = (1, 1, 1, 1)
    if name in parts.GLOWS:
        p.inputs["Base Color"].default_value = (0, 0, 0, 1)
    if name in parts.GLOWS + parts.LET_THROUGH and not flat:
        p.inputs["Emission Color"].default_value, p.inputs["Emission Strength"].default_value = (1, 1, 1, 1), 1
    picture = None
    if name == parts.PROPS:
        picture = pictures["models_colour"]
    elif flat and name in gains:
        picture = pack_picture(name, "diff.png")
    if picture:
        n = t.nodes.new("ShaderNodeTexImage")
        n.image = picture
        t.links.new(n.outputs[0], p.inputs["Base Color"])
    if name == parts.PROPS and not flat:
        n, s = t.nodes.new("ShaderNodeTexImage"), t.nodes.new("ShaderNodeSeparateColor")
        n.image = pictures["models_shine"]
        t.links.new(n.outputs[0], s.inputs[0])
        t.links.new(s.outputs[1], p.inputs["Roughness"])
        t.links.new(s.outputs[2], p.inputs["Metallic"])
        n, q = t.nodes.new("ShaderNodeTexImage"), t.nodes.new("ShaderNodeNormalMap")
        n.image = pictures["models_relief"]
        t.links.new(n.outputs[0], q.inputs["Color"])
        t.links.new(q.outputs[0], p.inputs["Normal"])
    if flat:
        d, v = t.nodes.new("ShaderNodeBsdfDiffuse"), t.nodes.new("ShaderNodeVertexColor")
        v.layer_name = "Color"
        x = t.nodes.new("ShaderNodeVectorMath")
        x.operation = "MULTIPLY"
        s = p.inputs["Base Color"]
        if s.is_linked:
            t.links.new(s.links[0].from_socket, x.inputs[0])
        else:
            x.inputs[0].default_value = s.default_value[:3]
        t.links.new(v.outputs[0], x.inputs[1])
        k = t.nodes.new("ShaderNodeVectorMath")
        k.operation = "SCALE"
        k.inputs[3].default_value = gains.get(name, 1)
        t.links.new(x.outputs[0], k.inputs[0])
        t.links.new(k.outputs[0], d.inputs[0])
        t.links.new(d.outputs[0], out.inputs[0])
        for n in [n for n in t.nodes if n.type == "TEX_IMAGE"]:
            u = t.nodes.new("ShaderNodeUVMap")
            u.uv_map = "UVMap"
            t.links.new(u.outputs[0], n.inputs[0])
    return m


# ---------------------------------------------------------------- the lightmap
def unwrap(heap, rows):
    """The second uv: every seen triangle once, each thing at the detail parts.py gives it."""
    detail = np.array([parts.DETAIL.get(n, 1.0) for n in heap.names])
    size = np.ones(len(heap.co))
    size[heap.tri.ravel()] = np.repeat(detail[heap.obj], 3)
    real = heap.co
    heap.co = (real * size[:, None]).astype(np.float32)
    me = mesh_of(heap, rows, "unwrap", [], np.zeros(len(rows)))
    heap.co = real
    me.uv_layers.new(name="light")
    o = put(me)
    only(o)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0, area_weight=0)
    bpy.ops.object.mode_set(mode="OBJECT")
    a, b, c = (heap.co[heap.tri[rows][:, k]] for k in range(3))
    for _ in range(8):
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.uv.select_all(action="SELECT")
        bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", margin_method="FRACTION", margin=2.2 / LIGHT, shape_method="CONCAVE")
        bpy.ops.object.mode_set(mode="OBJECT")
        uv = np.empty(len(me.loops) * 2, np.float32)
        me.uv_layers["light"].data.foreach_get("uv", uv)
        uv = uv.reshape(-1, 3, 2)
        folded = doubled(uv, LIGHT)
        if not len(folded):
            break
        folded = np.union1d(folded, doubled(uv, LIGHT * 4))      # a finer look finds what the next packing would bring up
        alone(uv, folded, a, b, c)
        me.uv_layers["light"].data.foreach_set("uv", uv.ravel())
    else:
        stop(f"{len(folded)} triangles still share lightmap texels", "the unwrap folds: look at `unwrap`")
    D.objects.remove(o)
    metres = np.linalg.norm(np.cross(b - a, c - a), axis=1).sum() / 2
    e, f = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
    share = np.abs(e[:, 0] * f[:, 1] - e[:, 1] * f[:, 0])
    walls = detail[heap.obj[rows]] == 1
    m1 = (np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2)[walls].sum()
    say(f"unwrapped {metres:.0f} m2 onto {share.sum() / 2:.0%} of the lightmap; {100 * math.sqrt(m1 / (share[walls].sum() / 2)) / LIGHT:.1f} cm a texel at detail 1")
    return uv


def doubled(uv, side):
    """The triangles that lie over another's texel centres, on a picture of `side` texels."""
    owned, out = np.zeros((side, side), bool), []
    for i, t in enumerate(uv.astype(np.float64) * side - .5):
        lo, hi = np.maximum(np.ceil(t.min(0)), 0).astype(int), np.minimum(np.floor(t.max(0)), side - 1).astype(int)
        if (hi < lo).any():
            continue
        x, y = np.meshgrid(np.arange(lo[0], hi[0] + 1), np.arange(lo[1], hi[1] + 1))
        d = [(t[(k + 1) % 3, 0] - t[k, 0]) * (y - t[k, 1]) - (t[(k + 1) % 3, 1] - t[k, 1]) * (x - t[k, 0]) for k in range(3)]
        inside = ((d[0] > 1e-6) & (d[1] > 1e-6) & (d[2] > 1e-6)) | ((d[0] < -1e-6) & (d[1] < -1e-6) & (d[2] < -1e-6))
        here = owned[lo[1]:hi[1] + 1, lo[0]:hi[0] + 1]
        if (here & inside).any():
            out.append(i)
        here |= inside
    say(f"lightmap at {side}: {owned.mean():.0%} covered, {len(out)} triangles fold over others")
    return np.array(out, int)


def alone(uv, rows, a, b, c):
    """Takes these triangles out of their islands: each flat by itself, at the detail the rest has."""
    twice = lambda e, f: np.abs(e[:, 0] * f[:, 1] - e[:, 1] * f[:, 0])
    scale = math.sqrt(twice(uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]).sum() / np.linalg.norm(np.cross(b - a, c - a), axis=1).sum())
    for k, t in enumerate(rows):
        e, f = b[t] - a[t], c[t] - a[t]
        wide = max(np.linalg.norm(e), 1e-9)
        along = f @ e / wide
        uv[t] = np.array([(0, 0), (wide, 0), (along, math.sqrt(max(f @ f - along ** 2, 0)))]) * scale + (2 + k % 97, k // 97)


def calm(rgb):
    """Blender's denoiser over a light picture."""
    scene = bpy.context.scene
    h, w = rgb.shape[:2]
    i = linear_picture((w, h), "grain")
    i.pixels.foreach_set(np.dstack([rgb, np.ones((h, w))]).astype(np.float32).ravel())
    i.update()
    t = D.node_groups.new("Calm", "CompositorNodeTree")
    t.interface.new_socket("Image", in_out="OUTPUT", socket_type="NodeSocketColor")
    a, b, c = t.nodes.new("CompositorNodeImage"), t.nodes.new("CompositorNodeDenoise"), t.nodes.new("NodeGroupOutput")
    a.image = i
    t.links.new(a.outputs[0], b.inputs[0])
    t.links.new(b.outputs[0], c.inputs[0])
    scene.compositing_node_group = t
    scene.render.use_compositing = True
    if scene.camera is None:
        scene.camera = put_camera()
    out = rendered((w, h), os.path.join(WORK, "calm.exr"))
    scene.compositing_node_group = None
    D.images.remove(i)
    return np.maximum(out, 0)


def rendered(size, path):
    """The scene's picture as linear light, rows bottom first."""
    r = bpy.context.scene.render
    r.resolution_x, r.resolution_y, r.resolution_percentage, r.filepath = *size, 100, path
    r.image_settings.file_format, r.image_settings.color_depth, r.image_settings.color_mode = "OPEN_EXR", "32", "RGB"
    bpy.ops.render.render(write_still=True)
    i = D.images.load(path)
    out = np.empty(size[0] * size[1] * 4, np.float32)
    i.pixels.foreach_get(out)
    D.images.remove(i)
    return out.reshape(size[1], size[0], 4)[..., :3]


def put_camera():
    c = D.objects.new("eye", D.cameras.new("eye"))
    bpy.context.scene.collection.objects.link(c)
    return c


def bake_light(live):
    """In cd/m2 of a white wall: the live lamps' bounce, or everything else whole. Rows bottom first."""
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "bake.blend"), load_ui=False)
    scene, target = bpy.context.scene, D.objects["seen"]
    room.cycles(scene, LIGHT_SAMPLES)
    for l in SPEC["lamps"]:
        if l["live"] == live:
            room.shine(l)
    if live:
        scene.world = D.worlds.new("dark")
        scene.world.use_nodes = True
        next(n for n in scene.world.node_tree.nodes if n.type == "BACKGROUND").inputs[1].default_value = 0
    else:
        room.night_sky(SPEC["night"], scene)
    target.data.uv_layers.active = target.data.uv_layers["light"]
    b = scene.render.bake
    b.margin, b.margin_type, b.use_clear = 4, "EXTEND", True
    b.use_pass_color, b.use_pass_indirect, b.use_pass_direct = False, True, not live
    a = calm(bake_into(target, linear_picture((LIGHT, LIGHT)), "DIFFUSE"))
    say("baked and calmed")
    if not live:
        b.normal_space, scene.cycles.samples = "OBJECT", 1
        up = bake_into(target, linear_picture((LIGHT, LIGHT), "up"), "NORMAL")[..., 2:] * 2 - 1
        night = SPEC["night"]
        a += night["indoors"] * night["nits"] * np.array(night["high"], np.float32) * (1 + np.minimum(up, 0))
    np.save(os.path.join(WORK, STAGE + ".npy"), a)


def stand():
    """What a tank gets there: the room's mean light, cd/m2, over each half-space, weighted as a face that looks up, level or
    down gathers it, from its place as high as the eye looks. The tank is not in it: its own shadow is the game's to add."""
    bpy.ops.wm.open_mainfile(filepath=os.path.join(WORK, "bake.blend"), load_ui=False)
    scene, size = bpy.context.scene, (512, 256)
    room.cycles(scene, 256)
    for l in SPEC["lamps"]:
        room.shine(l).visible_camera = False
    room.night_sky({**SPEC["night"], "seen": 1}, scene)     # the camera stands for the tank's faces, which get the whole sky
    c = put_camera()
    scene.camera, c.location, c.rotation_euler = c, (*SPEC["place"], SPEC["view"]["looks_at"][2]), (math.pi / 2, 0, 0)
    c.data.type, c.data.panorama_type, c.data.clip_start = "PANO", "EQUIRECTANGULAR", .02
    a = rendered(size, os.path.join(WORK, "around.exr"))
    up, turn = ((np.arange(n) + .5) / n - .5 for n in size[::-1])
    up, turn = up[:, None] * math.pi, turn[None] * math.tau

    def gathered(facing):
        w = (np.clip(facing, 0, 1) * np.cos(up) * np.ones(size[::-1]))[..., None]
        return (a * w).sum((0, 1)) / w.sum()
    sides = [gathered(np.cos(turn - k * math.pi / 2) * np.cos(up)) for k in range(4)]
    got = {"up": gathered(np.sin(up)), "level": np.mean(sides, 0), "down": gathered(-np.sin(up))}
    json.dump({k: v.tolist() for k, v in got.items()}, open(os.path.join(WORK, "stand.json"), "w"))
    say("the stand gets, cd/m2:", {k: v.round(3).tolist() for k, v in got.items()}, "each side", [s.round(2).tolist() for s in sides])


# ---------------------------------------------------------------- files
def ron_text(v, deep=0):
    pad = "    " * (deep + 1)
    if isinstance(v, bool):
        return str(v).lower()
    if isinstance(v, room.ron.Call):
        return v.name
    if isinstance(v, tuple) and isinstance(v[-1], room.ron.Call) and v[-1].name in room.LABELS:
        return f'({ron_text(v[0])}, Derived("room.ron"))'
    if isinstance(v, dict) and "__struct__" in v:
        return v["__struct__"] + "(" + ", ".join(f"{k}: {ron_text(x)}" for k, x in v.items() if k != "__struct__") + ")"
    if isinstance(v, str):
        return json.dumps(v)
    if isinstance(v, (int, float)):
        return repr(float(v))
    if isinstance(v, tuple):
        return "(" + ", ".join(ron_text(x) for x in v) + ")"
    if isinstance(v, list):
        return "[\n" + "".join(f"{pad}{ron_text(x, deep + 1)},\n" for x in v) + "    " * deep + "]"
    if "__map__" in v:
        return "{\n" + "".join(f"{pad}{json.dumps(k)}: {ron_text(x, deep + 1)},\n" for k, x in v["__map__"].items()) + "    " * deep + "}"
    return "(\n" + "".join(f"{pad}{k}: {ron_text(x, deep + 1)},\n" for k, x in v.items()) + "    " * deep + ")"


def outside():
    """The yard's ground with its skirts and the card behind it, whose corners carry v = 2, and the quad in the doorway that
    rain is drawn on. The game gives each its material, by its name. v runs as the pictures' rows do."""
    z, y = np.load(os.path.join(WORK, "ground.npz")), SPEC["yard"]
    at, uv, tri = z["at"], z["uv"], z["tri"]
    for u, to in ((0, -y["skirt"]), (1, y["skirt"])):       # past the doorway, each edge goes on to the side
        edge = np.nonzero((uv[:, 0] == u) & (at[:, 1] <= 0))[0]
        end = len(at) + np.arange(len(edge))
        at, uv = np.concatenate([at, np.column_stack([np.full(len(edge), to), at[edge, 1:]])]), np.concatenate([uv, uv[edge]])
        a, b = (end, edge) if u == 0 else (edge, end)
        a, b, c, d = a[:-1], b[:-1], b[1:], a[1:]
        tri = np.concatenate([tri, np.stack([a, c, b], -1), np.stack([a, d, c], -1)])
    quad = lambda xs, zs, out: [(xs[a], -out, zs[b]) for a, b in ((0, 0), (0, 1), (1, 1), (1, 0))]       # faces the room
    first, (x0, x1, top) = len(at), y["doorway"]        # the quad goes a little into the sill and the lintel
    card = quad((-y["skirt"], y["skirt"]), (y["card_z"][0], y["skirt"]), y["far"])
    return {
        "yard": (np.concatenate([at, card]), np.concatenate([uv, np.full((4, 2), 2)]),
                 np.concatenate([tri, [(first, first + 1, first + 2), (first, first + 2, first + 3)]])),
        "rain": (np.array(quad((x0, x1), (-.05, top + .02), 0)), np.array([(0, 0), (0, 1), (1, 1), (1, 0)]), np.array([(0, 1, 2), (0, 2, 3)])),
    }


def write_glb(heap, names, colour, light, gains, pictures):
    """One mesh a material in each side of the hall, by whose name the game knows the side; the yard's two are the front's."""
    for o in list(bpy.context.scene.collection.all_objects):
        o.select_set(False)
    out, draws = [], []
    made = {}
    for g in parts.SIDES:
        for n in sorted(set(names[heap.side == g])):
            if n not in made:
                made[n] = game_material(n, gains, pictures)
            on = np.nonzero((heap.side == g) & (names == n))[0]
            me = mesh_of(heap, on, f"{g} {n}", [made[n]], np.zeros(len(on)))
            uv_layer(me, "UVMap", heap.uv[on])
            uv_layer(me, "light", light[on])
            me.uv_layers.active = me.uv_layers["UVMap"]
            paint(me, colour[on])
            out.append(put(me))
            draws.append((g, n, len(on)))
    for n, (at, uv, tri) in outside().items():
        me = D.meshes.new(f"front {n}")
        me.from_pydata(at.tolist(), [], tri.tolist())
        me.polygons.foreach_set("use_smooth", [True] * len(tri))
        me.materials.append(D.materials.new(n))
        uv_layer(me, "UVMap", np.column_stack([uv[:, 0], 1 - uv[:, 1]])[tri.ravel()])      # the file's v runs down
        out.append(put(me))
        draws.append(("front", n, len(tri)))
    for o in out:
        o.select_set(True)
    raw = os.path.join(WORK, "room-raw.glb")
    bpy.ops.export_scene.gltf(filepath=raw, export_format="GLB", use_selection=True, export_yup=True, export_animations=False,
                              export_tangents=True, export_normals=True, export_texcoords=True, export_vertex_color="ACTIVE", export_all_vertex_colors=False,
                              export_materials="EXPORT", export_image_format="AUTO", export_skins=False, export_morph=False)
    env = {k: v for k, v in os.environ.items() if not k.startswith("PYTHON")}
    subprocess.run([str(room.REPO / "scripts/encode-tank-ktx2.sh"), raw, os.path.join(OUT, "room.glb")], check=True, cwd=room.REPO, env=env)
    return draws


def digest(path):
    """A file's sha256; of a folder, the sha256 of its files' names and theirs."""
    if os.path.isdir(path):
        inside = sorted(os.path.relpath(os.path.join(at, f), path) for at, _, files in os.walk(path) for f in files)
        return hashlib.sha256("".join(f"{f} {digest(os.path.join(path, f))}\n" for f in inside).encode()).hexdigest()
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def write_baked(gains, white, bounce):
    """What the game must know of the files: what they were made of, and the numbers only the bake can tell. The sources are read
    from this run's copies, which every stage worked from."""
    neat = lambda v: round(float(v), 6)
    shipped = {f"garage/{f}": digest(os.path.join(OUT, f)) for f in MADE}
    shipped |= {f: digest(room.REPO / "assets" / f) for f in (maps + "_diff.ktx2" for maps, _ in parts.PACKS.values())}
    art = "".join(f"//   {f} {digest(os.path.join(WORK, 'art', f))}\n" for f in ("room-2.blend", "credits.txt", "models", "textures"))
    text = ron_text({"from": room.source(), "shipped": {"__map__": shipped},
                     "sources": {"__map__": {f: digest(room.REPO / f) for f in ("scripts/garage/parts.py",)}},
                     "packs": {"__map__": {p: {"maps": parts.PACKS[p][0], "gain": neat(k)} for p, k in gains.items()}},
                     "white": {k: neat(v) for k, v in white.items()}, "bounce": {k: tuple(map(neat, v)) for k, v in bounce.items()}})
    open(os.path.join(OUT, "baked.ron"), "w").write(
        "// Written by scripts/garage/export.sh, never by hand. What the files beside this one were made of, each by its sha256; when one\n"
        "// is another now, that command makes them anew.\n"
        "// from: room.ron's `baked` block. shipped: the files themselves and the colours they were reckoned with, under assets/. The\n"
        "// game refuses to start when either differs.\n"
        "// sources: what the game does not carry. A test in src/garage/room.rs compares it. The exporter's own code is not in it: that\n"
        "// would ask for a new bake after every comment.\n"
        "// The scene is in the private art repository, so nothing here can compare it. The files were made from its garage/\n" + art +
        "// packs: the surface maps a material of that name wears, under assets/, and what their colour is multiplied by: a\n"
        "// vertex colour in room.glb stops at 1.\n"
        "// white: cd/m2 of full white in yard.ktx2 and night.ktx2.\n"
        "// bounce: what a face of the tank that looks up, level or down gets from the lit room, cd/m2.\n" + text + "\n")


def write_credits(known, used, painted):
    lines = ["Everything here comes from Poly Haven (https://polyhaven.com) under CC0 1.0", "(https://creativecommons.org/publicdomain/zero/1.0/), or was modelled for Overmatch, but curve.ktx2: a table of",
             "the AgX view that ships with Blender, by Troy Sobotka, Zijun Eary Zhou, Mark Faderbauer and Sakari Kapanen",
             "(https://github.com/EaryChow/AgX).", ""]
    for title, group in (("Models in room.glb, simplified and painted onto one picture:", sorted(used & set(known))),
                         ("Texture packs it wears, shipped beside it:", list(parts.PACKS)),
                         ("Texture packs painted into yard.ktx2 and night.ktx2:", sorted(painted))):
        if group:
            lines += [title] + [f"  {known[k]}" if k in known else f"  {k}: see assets/constructions/{k}/cc.txt" for k in group] + [""]
    open(os.path.join(OUT, "cc.txt"), "w", encoding="utf-8").write("\n".join(lines))


# ---------------------------------------------------------------- the stages
def shape():
    bpy.ops.wm.open_mainfile(filepath=SCENE, load_ui=False)
    known = credits()
    blinds()
    todo = sort_objects()
    used = check_credits([D.objects[n] for n, _ in todo], known)
    heap, models = gather(todo, known)
    say(len(todo), "objects,", len(heap.tri), "triangles")
    check_hall(heap)
    check_sightlines(heap)
    free_room(heap)
    if TROUBLE:
        stop(*TROUBLE)
    keep = seen(heap)
    say("seen by an eye:", int(keep.sum()), "triangles")
    pictures = paint_picture()
    colour = stains(heap)
    names, colour, gains = worn(heap, known, colour)
    say("gains", {k: round(v, 3) for k, v in gains.items()})
    rows = np.nonzero(keep)[0]
    light = unwrap(heap, rows)
    # the bake's scene: what goes out, what is never seen but still casts, the yard's ground under the night
    ground = D.objects["Yard ground"]
    for o in list(D.objects):
        if o != ground:
            D.objects.remove(o)
    slots = sorted(set(names))
    flat = [game_material(n, gains, pictures, flat=True) for n in slots]
    index = np.array([slots.index(n) for n in names])
    for part, name in ((rows, "seen"), (np.nonzero(~keep)[0], "never seen")):
        me = mesh_of(heap, part, name, flat, index[part])
        uv_layer(me, "UVMap", heap.uv[part])
        if name == "seen":
            uv_layer(me, "light", light)
        paint(me, colour[part])
        put(me)
    D.orphans_purge(do_recursive=True)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "bake.blend"), copy=True)
    np.savez(os.path.join(WORK, "shape.npz"), co=heap.co, tri=heap.tri[rows], nor=heap.nor[rows], uv=heap.uv[rows], obj=heap.obj[rows],
             side=heap.side[rows].astype(str), names=np.array(heap.names), worn=names[rows], colour=colour[rows], light=light,
             used=np.array(sorted(used)), gains=json.dumps(gains))


def write():
    z = np.load(os.path.join(WORK, "shape.npz"))
    heap = Heap()
    for k in ("co", "tri", "nor", "uv", "obj", "side"):
        setattr(heap, k, z[k])
    heap.names, gains = z["names"].tolist(), json.loads(str(z["gains"]))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    pictures = {n: D.images.load(os.path.join(WORK, n + ".png")) for n in ("models_colour", "models_shine", "models_relief")}
    for n, i in pictures.items():
        i.colorspace_settings.name = "sRGB" if n == "models_colour" else "Non-Color"
    picture = np.load(os.path.join(WORK, "bounce.npy")) + np.load(os.path.join(WORK, "whole.npy"))
    ktx2.write(os.path.join(OUT, "light.ktx2"), picture[::-1])
    ktx2.write(os.path.join(OUT, "curve.ktx2"), curve.table(room.srgb_to_linear))
    say("lightmap: mean", round(float(picture.mean()), 3), "brightest", round(float(picture.max()), 1), "cd/m2")
    draws = write_glb(heap, z["worn"], z["colour"], z["light"], gains, pictures)
    yard, known = json.load(open(os.path.join(WORK, "yard.json"))), credits()
    bare = [n for n in yard["used"] if not owner(n, known)]
    if bare:
        stop("a download in the yard nobody is credited for: " + "; ".join(bare), f"add its line (name, author, page, licence) to {CREDITS}")
    write_baked(gains, yard["white"], json.load(open(os.path.join(WORK, "stand.json"))))
    write_credits(known, set(z["used"].tolist()), {owner(n, known) for n in yard["used"]})
    for g, n, t in draws:
        print(f"  {g:10s} {n:28s} {t:6d}")
    print("DRAWS", len(draws), "TRIANGLES", sum(d[2] for d in draws), {g: sum(d[2] for d in draws if d[0] == g) for g in parts.SIDES})
    for f in (*MADE, "baked.ron", "cc.txt"):
        print("FILE", f, os.path.getsize(os.path.join(OUT, f)))


{"shape": shape, "bounce": lambda: bake_light(True), "whole": lambda: bake_light(False), "stand": stand, "write": write}[STAGE]()
