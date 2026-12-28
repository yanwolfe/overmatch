"""What the doorway shows, from a copy of br2's scene: yard.ktx2, night.ktx2, rain.ktx2, and the ground's shape for room.glb.

bl.sh yard_bake.py <work folder> <out> <stage>, from the copies export.sh leaves in the work folder

  ground   the fan of ground seen from beside the tank, and the light on it. Leaves ground.npz
  night    the painted card: houses, the land past the fan, the sky. Leaves night.npz
  files    the three pictures, and yard.json for export_room.py's `write`; reads no scene
Places are the room's; light is in cd/m2. In both light pictures row 0 is v 0: the doorway, and the card's foot. The scene is never saved.
"""
import bpy, json, math, os, subprocess, sys, time
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
import pictures, room  # noqa: E402

WORK, OUT, STAGE = [os.path.abspath(a) if "/" in a else a for a in sys.argv[sys.argv.index("--") + 1:]]
SCENE = os.path.join(WORK, "art/room-2.blend")
SPEC = room.load()
YARD = SPEC["yard"]
EYE = YARD["seen_from"]

# Resolution: 9,000 triangles; a 10 cm ridge keeps its shape and hides the water behind it.
COLUMNS, ROWS = 90, 50
# Resolution: as many rows as columns, for the eye looks along the mud: across, a texel is at most a pixel at 1080p from
# the hall's rear; along, a pixel spans three or four, and with half the rows the tread marks run together.
GROUND = (1024, 1024)
# Resolution: a texel is at most a pixel at 1080p from the hall's rear.
NIGHT = (2048, 512)
RAIN = (512, 1024)
# Resolution: rays a texel; nothing takes the grain out, so the ground's light needs more than the lightmap's.
SAMPLES = 256
# Resolution: texels each way, rows and columns, that a glint is held against: more would dim a rail, 5 texels wide.
GLINT = (2, 2)
SOURCES = ["Yard ground", "Rails", "Board over the mud 1", "Board over the mud 2"]
OWN = ("yard_prints",)      # pictures br2 drew itself: nobody to credit

D = bpy.data
T0 = time.time()


def say(*a):
    print(f"[{time.time() - T0:6.1f}s]", *a, flush=True)


def opened(lit):
    """The scene with room.ron's night, and its lamps if `lit`; no lamp of its own."""
    bpy.ops.wm.open_mainfile(filepath=SCENE, load_ui=False)
    scene = bpy.context.scene
    for o in [o for o in D.objects if o.type in ("LIGHT", "LIGHT_PROBE")]:
        D.objects.remove(o)
    for l in SPEC["lamps"]:        # their bodies stand at the scene's places, not room.ron's
        hide(n for n in (l["name"], l["name"] + " head", l["name"] + " flex") if n in D.objects)
        if lit:
            room.shine(l)
    room.night_sky(SPEC["night"], scene)
    for m in list(scene.timeline_markers):
        scene.timeline_markers.remove(m)
    scene.camera = D.objects.new("eye", D.cameras.new("eye"))
    scene.collection.objects.link(scene.camera)
    scene.camera.location, scene.camera.rotation_euler = EYE, (math.pi / 2, 0, math.pi)     # out of the doorway, level
    return scene


def hide(names=(), collections=()):
    for o in [D.objects[n] for n in names] + [o for c in collections for o in D.collections[c].all_objects]:
        o.hide_render = True


def downloads(objects):
    """Every picture these wear, for the credits."""
    return sorted({n.image.name for o in objects for s in o.material_slots if s.material and s.material.node_tree
                   for n in s.material.node_tree.nodes if n.type == "TEX_IMAGE" and n.image and not n.image.name.startswith(OWN)})


def pixels(image):
    a = np.empty(image.size[0] * image.size[1] * 4, np.float32)
    image.pixels.foreach_get(a)
    return a.reshape(image.size[1], image.size[0], 4)


# ---------------------------------------------------------------- the ground
def fan():
    """Rows even on the screen as seen from EYE, dropped onto the scene's own ground."""
    tree = BVHTree.FromObject(D.objects["Yard ground"], bpy.context.evaluated_depsgraph_get())
    a, b = 1 / (EYE[1] + YARD["near"]), 1 / (EYE[1] + YARD["far"])
    at, uv = [], []
    for v in np.linspace(0, 1, ROWS + 1):
        out = 1 / (a + (b - a) * v) - EYE[1]
        x0, x1 = (c + k * max(out, 0) for c, k in (YARD["left"], YARD["right"]))
        for u in np.linspace(0, 1, COLUMNS + 1):
            x = x0 + (x1 - x0) * u
            hit = tree.ray_cast(Vector((x, -out, 5)), Vector((0, 0, -1)))[0]
            at.append((x, -out, max(hit.z if hit else 0, -.3)))
            uv.append((u, v))
    i = np.arange(len(at)).reshape(ROWS + 1, COLUMNS + 1)
    a, b, c, d = i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]
    tri = np.concatenate([np.stack([a, c, b], -1).reshape(-1, 3), np.stack([a, d, c], -1).reshape(-1, 3)])      # wound to face up
    return np.array(at, np.float32), np.array(uv, np.float32), tri


def ground():
    scene = opened(lit=True)
    # one yard for every tank: whatever is loose stays out, and so do the leaves, as in the room's own light. The houses are
    # the card's. The slab would shade the mud that dips under it to black, and that shows as a line along its edge
    hide(["Door leaf left", "Door leaf right", "Grass in the yard", "Workshop floor"], ["Rain", "Tank", "Village"])
    at, uv, tri = fan()
    me = D.meshes.new("Fan")
    me.from_pydata(at.tolist(), [], tri.tolist())
    me.uv_layers.new(name="UV").data.foreach_set("uv", uv[tri.ravel()].ravel())
    me.polygons.foreach_set("use_smooth", [True] * len(tri))
    target, cage = D.objects.new("Fan", me), D.objects.new("Cage", me.copy())
    for o in (target, cage):
        scene.collection.objects.link(o)
    # the bake looks straight down from the lifted cage, or slopes would pull rails and boards aside
    cage.location.z, cage.hide_render = .4, True
    for k in ("camera", "diffuse", "glossy", "transmission", "volume_scatter", "shadow"):
        setattr(target, "visible_" + k, False)
    m = D.materials.new("Fan")
    m.use_nodes = True
    image = D.images.new("bake", *GROUND, alpha=True, float_buffer=True)
    image.colorspace_settings.name = "Linear Rec.709"
    n = m.node_tree.nodes.new("ShaderNodeTexImage")
    n.image, m.node_tree.nodes.active = image, n
    me.materials.append(m)

    room.cycles(scene, SAMPLES)
    scene.cycles.glossy_bounces, scene.cycles.sample_clamp_indirect = 2, 4 * 112.5      # br2's light times its lumens a watt
    sources = [D.objects[k] for k in SOURCES]
    for o in scene.objects:
        o.select_set(o in sources or o == target)
    bpy.context.view_layer.objects.active = target
    scene.render.bake.view_from = "ACTIVE_CAMERA"

    def bake(kind, samples, *passes):
        scene.cycles.samples = samples
        bpy.ops.object.bake(type=kind, use_selected_to_active=True, use_cage=True, cage_object="Cage", use_clear=True, margin=0,
                            **({"pass_filter": set(passes)} if passes else {}))
        say("baked", kind, *passes)
        return pixels(image)[..., :3].copy()
    t = D.materials["Yard mud"].node_tree
    pool = pool_of(t)
    # what water gives back is the game's work: here it has no shine, so nothing is mirrored twice
    dry = t.nodes.new("ShaderNodeMath")
    dry.operation, dry.inputs[1].default_value, dry.inputs[2].default_value = "MULTIPLY_ADD", -.5, .5
    t.links.new(pool, dry.inputs[0])
    t.links.new(dry.outputs[0], next(n for n in t.nodes if n.type == "BSDF_PRINCIPLED").inputs["Specular IOR Level"])
    flat = bake("COMBINED", SAMPLES, "DIRECT", "INDIRECT", "DIFFUSE", "EMIT")
    shine = bake("GLOSSY", SAMPLES, "DIRECT", "INDIRECT", "COLOR")
    used = downloads(sources)
    for o in sources:       # where water stands, and none on rails or boards
        for s in o.material_slots:
            k = s.material.node_tree
            e = k.nodes.new("ShaderNodeEmission")
            e.inputs[0].default_value = (0, 0, 0, 1)
            k.links.new(e.outputs[0], next(n for n in k.nodes if n.type == "OUTPUT_MATERIAL").inputs[0])
            if k == t:
                k.links.new(pool, e.inputs[0])
    water = bake("EMIT", 16)[..., 0]
    np.savez(os.path.join(WORK, "ground.npz"), at=at, uv=uv, tri=tri, flat=flat, shine=shine, water=water, used=np.array(used))


def pool_of(tree):
    """The mud's own ramp from standing depth to open water: the only one that runs from -.007 to .009."""
    for n in tree.nodes:
        if n.type == "MAP_RANGE" and abs(n.inputs[1].default_value + .007) < 1e-5 and abs(n.inputs[2].default_value - .009) < 1e-5:
            return n.outputs[0]
    raise SystemExit("no pool ramp in the mud: br2's `make_mud` has changed; name the ramp that drives its last colour mix")


# ---------------------------------------------------------------- the card
def night():
    """What stands past the fan, from EYE onto a flat card at `far`."""
    scene = opened(lit=False)
    hide(["Yard work lamp", "Yard work lamp head"], ["Building", "Props", "Tank", "Rain"])
    (x0, x1), (z0, z1) = YARD["card_x"], YARD["card_z"]
    wide, high, eye, r = x1 - x0, z1 - z0, scene.camera.data, scene.render
    r.resolution_x, r.resolution_y, r.resolution_percentage = *NIGHT, 100
    tall = high / wide * NIGHT[0] / NIGHT[1]        # a texel's height over its width
    r.pixel_aspect_x, r.pixel_aspect_y = max(1, 1 / tall), max(1, tall)
    eye.sensor_fit, eye.sensor_width, eye.lens = "HORIZONTAL", 36, 36 * (EYE[1] + YARD["far"]) / wide
    eye.shift_x, eye.shift_y = -((x0 + x1) / 2 - EYE[0]) / wide, ((z0 + z1) / 2 - EYE[2]) / wide      # it looks along -Y: right is -X
    eye.clip_start, eye.clip_end = 38, 400
    # the scene's own EEVEE: there the whole sky lights the walls, as in the approved picture; Cycles halves them
    assert r.engine == "BLENDER_EEVEE", r.engine
    r.image_settings.file_format, r.image_settings.color_mode, r.image_settings.color_depth = "OPEN_EXR", "RGBA", "32"

    def shot(clear):
        r.film_transparent, r.filepath = clear, os.path.join(WORK, "night.exr")
        bpy.ops.render.render(write_still=True)
        i = D.images.load(r.filepath)
        a = pixels(i)[:, ::-1].copy()        # u runs with X, like the ground's
        D.images.remove(i)
        return a
    light, cut = shot(False)[..., :3], shot(True)[..., 3]
    say("card painted")
    np.savez(os.path.join(WORK, "night.npz"), light=light, sky=1 - cut, used=np.array(downloads(D.collections["Village"].all_objects)))


# ---------------------------------------------------------------- the pictures
def files():
    g, n = (np.load(os.path.join(WORK, f + ".npz")) for f in ("ground", "night"))
    p = lambda name: os.path.join(WORK, name + ".png")
    water = g["water"]
    shine = pictures.calm(g["shine"], GLINT, YARD["glint"])
    light = (g["flat"] + shine) * (1 - YARD["rim"] * 4 * water * (1 - water))[..., None]
    white = {"yard": pictures.light_picture(p("yard"), light, water), "night": pictures.light_picture(p("night"), n["light"], n["sky"])}
    pictures.rain(p("rain"), RAIN, SPEC["rain"])
    for name, how in (("yard", ["-mip_srgb", "-mip_clamp"]), ("night", ["-mip_srgb", "-mip_clamp"]), ("rain", ["-linear", "-mip_linear"])):
        subprocess.run([os.environ.get("OVERMATCH_BASISU", "basisu"), "-uastc", "-ktx2", "-ktx2_zstandard_level", "9", "-mipmap", "-uastc_level", "2", *how, "-file", p(name),
                        "-output_file", os.path.join(OUT, name + ".ktx2")], check=True, stdout=subprocess.DEVNULL)
    json.dump({"white": white, "used": sorted({*g["used"].tolist(), *n["used"].tolist()})}, open(os.path.join(WORK, "yard.json"), "w"))
    say("full white, cd/m2:", {k: round(v, 3) for k, v in white.items()}, f"water over {float((water > .5).mean()):.1%} of the ground")
    for name in white | {"rain": 0}:
        print("FILE", name + ".ktx2", os.path.getsize(os.path.join(OUT, name + ".ktx2")))


{"ground": ground, "night": night, "files": files}[STAGE]()
