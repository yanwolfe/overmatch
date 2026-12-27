"""What the exporter's stages share: room.ron's `baked` block, the lamps in Blender, colours."""
import math, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = next(p for p in HERE.parents if (p / "scripts/prop/ron.py").exists())
sys.path.insert(0, str(REPO / "scripts/prop"))
sys.dont_write_bytecode = True
import ron  # noqa: E402

LABELS = {"Measured", "Derived", "Unknown", "Unit", "Taste", "StandIn", "Resolution"}


FILE = REPO / "assets/garage/room.ron"


def bare(v, at="room.ron"):
    """The values alone. A number without a label stops here, by name."""
    if type(v) is tuple and len(v) == 2 and isinstance(v[1], ron.Call) and v[1].name in LABELS:
        if not v[1].args or not str(v[1].args[0]).strip():
            raise SystemExit(f"{at}: the label {v[1].name} gives no reason")
        return v[0]
    if isinstance(v, dict):
        return {k: bare(x, f"{at}: {k}") for k, x in v.items()}
    if isinstance(v, list):
        return [bare(x, f"{at}[{i}]") for i, x in enumerate(v)]
    if isinstance(v, (str, bool, ron.Call)):
        return v
    raise SystemExit(f"{at}: {v!r} has no label")


def source():
    """The `baked` block as it is written: all the exporter reads of room.ron."""
    return ron.load(str(FILE))["baked"]


def load():
    r = bare(source())
    for l in r["lamps"]:
        how = l.pop("how")
        l["live"] = isinstance(how, dict)
        if l["live"]:
            l["full"] = how["full"]
        if not l.get("full", 0) < l["cone"] < 180:
            raise SystemExit(f"room.ron: {l['name']}: needs how.full < cone < 180 degrees")
        l["colour"] = black_body(l["kelvin"])
    return r


def black_body(kelvin):
    """Linear Rec.709 of a black body at luminance 1 (Kim et al. 2002, 1,667-25,000 K)."""
    t = 1000 / kelvin
    if kelvin < 4000:
        x = -.2661239 * t**3 - .2343589 * t**2 + .8776956 * t + .179910
    else:
        x = -3.0258469 * t**3 + 2.1070379 * t**2 + .2226347 * t + .240390
    if kelvin < 2222:
        y = -1.1063814 * x**3 - 1.34811020 * x**2 + 2.18555832 * x - .20219683
    elif kelvin < 4000:
        y = -.9549476 * x**3 - 1.37418593 * x**2 + 2.09137015 * x - .16748867
    else:
        y = 3.0817580 * x**3 - 5.87338670 * x**2 + 3.75112997 * x - .37001483
    X, Z = x / y, (1 - x - y) / y
    return (3.2404542 * X - 1.5371385 - .4985314 * Z, -.9692660 * X + 1.8760108 + .0415560 * Z, .0556434 * X - .2040259 + 1.0572252 * Z)


def srgb_to_linear(c):
    import numpy as np
    return np.where(c <= .04045, c / 12.92, ((np.maximum(c, 0) + .055) / 1.055) ** 2.4)


# ---------------------------------------------------------------- Blender from here on
def shine(lamp):
    """One Blender lamp whose picture is in cd/m2: a watt here is a lumen there, both spread over 4 pi."""
    import bpy
    from mathutils import Vector
    l = bpy.data.lights.new(lamp["name"], "SPOT")
    l.energy, l.color, l.shadow_soft_size, l.use_shadow = lamp["lumens"], (1, 1, 1), lamp["radius"], True
    l.use_nodes = True
    t = l.node_tree
    em = next(n for n in t.nodes if n.type == "EMISSION")
    em.inputs[0].default_value = (*lamp["colour"], 1)
    axis = (Vector(lamp["aim"]) - Vector(lamp["place"])).normalized()
    l.spot_size, l.spot_blend = math.radians(lamp["cone"]), 0 if lamp["live"] else 1
    if lamp["live"]:        # the game's falloff: between the edge and the full cone, squared
        edge, full = math.cos(math.radians(lamp["cone"] / 2)), math.cos(math.radians(lamp["full"] / 2))
        geo, dot = t.nodes.new("ShaderNodeNewGeometry"), t.nodes.new("ShaderNodeVectorMath")
        dot.operation = "DOT_PRODUCT"
        dot.inputs[1].default_value = axis
        t.links.new(geo.outputs["Incoming"], dot.inputs[0])
        ramp, square = t.nodes.new("ShaderNodeMapRange"), t.nodes.new("ShaderNodeMath")
        ramp.clamp = True
        ramp.inputs[1].default_value, ramp.inputs[2].default_value = edge, full
        square.operation = "MULTIPLY"
        t.links.new(dot.outputs["Value"], ramp.inputs[0])
        t.links.new(ramp.outputs[0], square.inputs[0])
        t.links.new(ramp.outputs[0], square.inputs[1])
        t.links.new(square.outputs[0], em.inputs[1])
    o = bpy.data.objects.new(lamp["name"], l)
    o.location, o.rotation_euler = lamp["place"], axis.to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(o)
    return o


def night_sky(night, scene):
    """br2's own sky, in cd/m2 and the game's colours: the eye sees `seen` of what the room gets."""
    t = scene.world.node_tree
    mix = next(n for n in t.nodes if n.type == "MIX" and n.data_type == "RGBA")
    mix.inputs[6].default_value, mix.inputs[7].default_value = (*night["low"], 1), (*night["high"], 1)
    k = next(n for n in t.nodes if n.type == "MIX" and n.data_type == "FLOAT")
    k.inputs[2].default_value, k.inputs[3].default_value = night["nits"], night["nits"] * night["seen"]


def cycles(scene, samples, bounces=4):
    c = scene.cycles
    scene.render.engine = "CYCLES"
    c.device, c.samples, c.use_adaptive_sampling = "CPU", samples, False
    scene.render.threads_mode, scene.render.threads = "FIXED", 7
    c.max_bounces, c.diffuse_bounces, c.glossy_bounces, c.transmission_bounces = bounces, bounces, min(bounces, 1), 0
    c.caustics_reflective = c.caustics_refractive = False
    c.sample_clamp_direct = c.sample_clamp_indirect = 0
