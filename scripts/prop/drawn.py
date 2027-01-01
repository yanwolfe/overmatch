"""Writes a prop the game draws by patches: its solids for the bake, and what is drawn on them.

A prop is a `Prop`: convex `Solid`s, which the laws hold and nothing draws, and `Patch`es, what a
player sees, in a near shape and in far ones. Its `look` is one pack of wood for all of it, or a `Surface` by name
where its parts are of boards, cloth and straw. `files` gives its three files:
`tools/constructions/<id>.pieces.ron`, its solids, and `<id>.drawn.glb` beside it (`shapes.py`), its patches,
both of which the construction bake cuts; and `assets/constructions/<id>/<id>.dressing.ron`, which says what
each patch hangs on and wears (`src/construction/view/wood.rs`). Metres of the construction frame: +y up, the
origin on the ground. Stdlib only.

A script of props calls `main`, which writes the files of each, or with `--check` compares them and exits 1 where
one is not what the script writes. Then the construction bake makes what the game reads of them.
"""

from __future__ import annotations

import argparse
import math
import sys
from pathlib import Path
from typing import NamedTuple

import ron
import shapes
import steady

REPO = Path(__file__).resolve().parents[2]

#: Decimals of a solid's corner: far under the cutter's micrometre, so a face's corners stay on one plane.
SOLID_DECIMALS = 9
#: Decimals of what is drawn, a tenth of a millimetre, and of its normals, which the game wants unit.
DRAWN_DECIMALS, NORMAL_DECIMALS = 4, 5


def add(a, b, by=1.0):
    return tuple(p + by * q for p, q in zip(a, b))


def dot(a, b):
    return sum(p * q for p, q in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    size = math.sqrt(dot(a, a))
    return tuple(p / size for p in a)


def between(a, b, share):
    return tuple(p + (q - p) * share for p, q in zip(a, b))


# ---- Solids ----

#: The matters with a grain, rows of `assets/materials/materials.ron`.
GRAINED = "Wood", "GreenSoftBroadleaf", "GreenHardBroadleaf", "Brushwood"


class Solid(NamedTuple):
    """One convex piece: of wood, dry or living, cut across its grain into lengths of about `length_m`, or of a
    matter without one, which goes whole."""

    name: str
    grain: tuple
    corners: list
    #: Corner numbers, counter-clockwise seen from outside.
    faces: list
    length_m: float
    matter: str = "Wood"
    #: The body it is a part of, all of whose pieces hold by their matter's own strength; None for one of its own.
    body: str | None = None

    def planes(self):
        """Each face's outward normal and how far out it lies."""
        for face in self.faces:
            a, b, c = (self.corners[k] for k in face[:3])
            normal = unit(cross(add(b, a, -1), add(c, a, -1)))
            yield normal, dot(normal, a)

    def volume_and_centre(self):
        volume, sum_ = 0.0, (0.0, 0.0, 0.0)
        for face in self.faces:
            a = self.corners[face[0]]
            for k in range(1, len(face) - 1):
                b, c = self.corners[face[k]], self.corners[face[k + 1]]
                part = dot(a, cross(b, c)) / 6
                volume += part
                sum_ = add(sum_, add(add(a, b), c), part / 4)
        return volume, tuple(p / volume for p in sum_)


def round_as(sides):
    """How far out the corners of a flat-sided pole lie, for each metre of a round one's radius of the
    same area."""
    return math.sqrt(2 * math.pi / (sides * steady.sin(2 * math.pi / sides)))


def prism(name, foot, top, length_m, grain):
    """The solid between two outlines of as many corners, both counter-clockwise seen from above, whose
    sides are plane."""
    count = len(foot)
    around = range(count)
    faces = [list(reversed(around)), [count + k for k in around]]
    faces += [[k, (k + 1) % count, count + (k + 1) % count, count + k] for k in around]
    return Solid(name, unit(grain), [*foot, *top], faces, length_m)


def log(name, foot, top, foot_thick_m, top_thick_m, length_m, foot_cut=None, top_cut=None):
    """An eight-sided solid from one point to another, of the same area as a round limb so thick; a flat
    side lies level under it, or toward +x where it stands upright. Its ends are square to it, or lie in
    the planes `foot_cut` and `top_cut`, each (normal, how far out)."""
    way = unit(add(top, foot, -1))
    level = cross((0.0, 1.0, 0.0), way)
    right = unit(level) if dot(level, level) > 1e-12 else (1.0, 0.0, 0.0)
    up = cross(way, right)
    rings = []
    for at, thick in ((foot, foot_thick_m), (top, top_thick_m)):
        out = round_as(8) * thick / 2
        turns = [2 * math.pi * (k + 0.5) / 8 for k in range(8)]
        rings.append([add(add(at, right, out * steady.cos(a)), up, out * steady.sin(a)) for a in turns])
    edges = [(a, add(b, a, -1)) for a, b in zip(*rings)]
    for ring, cut in enumerate((foot_cut, top_cut)):
        if cut:
            normal, out = cut
            rings[ring] = [
                add(at, along, (out - dot(normal, at)) / dot(normal, along)) for at, along in edges
            ]
    return prism(name, *rings, length_m, way)


# ---- What is drawn ----


class Patch(NamedTuple):
    """One limb's drawn wood. `held`: None in a far shape; the solid it is the skin of, by name; or the
    point of a solid it hangs from and goes whole with."""

    limb: str
    held: object
    #: (place, normal, place in the picture: metres of wood, down the picture with the grain).
    corners: list
    triangles: list
    #: The name of its `Surface`; None in a prop that wears one pack.
    wears: str | None = None
    #: Whether what it lies on hides its back, so that it needs none.
    lies: bool = False
    #: As `shapes.Shape` has them.
    shades: tuple = ()
    skies: tuple = ()


def tube(limb, held, spine, radii, sides, turned=0.0, cut=None, foot_cut=None):
    """A round limb of `sides` flats along the points `spine`; `turned` turns its corners round it,
    radians. `cut` closes its end with a face of that normal, through the last point, and `foot_cut` its
    beginning; without them the ends stay open."""
    corners, triangles, down = [], [], 0.0
    ahead = [unit(add(b, a, -1)) for a, b in zip(spine, spine[1:])]
    ahead = [ahead[0], *(unit(add(a, b)) for a, b in zip(ahead, ahead[1:])), ahead[-1]]
    # One way across the whole limb, so that no band of it is twisted.
    first = (1.0, 0.0, 0.0) if abs(ahead[0][0]) < 0.9 else (0.0, 0.0, 1.0)
    round_m = 2 * math.pi * sum(radii) / len(radii)
    for i, (at, way, radius) in enumerate(zip(spine, ahead, radii)):
        right = unit(add(first, way, -dot(first, way)))
        up = cross(way, right)
        down -= steady.dist(spine[i - 1], at) if i else 0.0
        for k in range(sides + 1):
            angle = turned + 2 * math.pi * k / sides
            out = add(tuple(steady.cos(angle) * p for p in right), up, steady.sin(angle))
            rim = add(at, out, radius)
            face = {0: foot_cut, len(spine) - 1: cut}.get(i)
            if face:
                rim = add(rim, way, dot(face, add(at, rim, -1)) / dot(face, way))
            corners.append((rim, out, (round_m * k / sides, down)))
    for i in range(len(spine) - 1):
        low, high = i * (sides + 1), (i + 1) * (sides + 1)
        for k in range(sides):
            triangles += [(low + k, low + k + 1, high + k + 1), (low + k, high + k + 1, high + k)]
    for end, face, way in ((-1, cut, 1), (0, foot_cut, -1)):
        if not face:
            continue
        rim, base = (len(spine) - 1) * (sides + 1) if end else 0, len(corners)
        right = unit(add(first, ahead[end], -dot(first, ahead[end])))
        up = cross(ahead[end], right)
        for k in range(sides)[::way]:
            at = corners[rim + k][0]
            inside = add(at, spine[end], -1)
            corners.append((at, face, (dot(inside, right), -way * dot(inside, up))))
        triangles += [(base, base + k, base + k + 1) for k in range(1, sides - 1)]
    return Patch(limb, held, corners, triangles)


def both_sides(limb, held, corners, triangles):
    """A flat patch and its back. The game draws a triangle from the side it faces alone, and lights each
    corner by its one normal, so the back has corners of its own."""
    back = [(at, tuple(-n for n in normal), uv) for at, normal, uv in corners]
    turned = [tuple(len(corners) + k for k in (a, c, b)) for a, b, c in triangles]
    return Patch(limb, held, [*corners, *back], [*triangles, *turned])


def backed(patch):
    """The patch, with a back if it is flat and one can see it."""
    if patch.lies or not faces_one_way(patch):
        return patch
    two = both_sides(patch.limb, patch.held, patch.corners, patch.triangles)
    return two._replace(wears=patch.wears)


def dressed(patches, wears):
    """The patches, each in the surface that `wears` names for its limb, and flat ones with a back."""
    return [backed(patch._replace(wears=wears(patch.limb))) for patch in patches]


def strip(limb, held, spine, across, widths):
    """A flat band along `spine`, as wide along `across` as `widths` says at each point, with its back."""
    corners, triangles, down = [], [], 0.0
    for i, at in enumerate(spine):
        low, high = spine[max(i - 1, 0)], spine[min(i + 1, len(spine) - 1)]
        normal = unit(cross(across, add(high, low, -1)))
        down -= steady.dist(spine[i - 1], at) if i else 0.0
        for side in (-0.5, 0.5):
            corners.append((add(at, across, side * widths[i]), normal, (side * widths[i], down)))
    for i in range(len(spine) - 1):
        a = 2 * i
        triangles += [(a, a + 1, a + 3), (a, a + 3, a + 2)]
    return both_sides(limb, held, corners, triangles)


def joined(limb, held, patches):
    """Several patches as one, which goes whole."""
    corners, triangles = [], []
    for patch in patches:
        triangles += [tuple(len(corners) + k for k in face) for face in patch.triangles]
        corners += patch.corners
    return Patch(limb, held, corners, triangles)


def modelled(name):
    """The shapes of a thing modelled in Blender, the near one first, each its patches: `parts/<name>.glb`, in the
    format of `shapes.py`, the thing standing on y = 0 with its front toward +z. A model brings every back that can
    be seen."""
    data = (Path(__file__).resolve().parent / "parts" / f"{name}.glb").read_bytes()
    return [
        [
            Patch(part, None, one.corners, one.triangles, lies=True, shades=one.shades, skies=one.skies)
            for part, one in parts.items()
        ]
        for parts in shapes.read(data)
    ]


def hung(patch, solid):
    """The patch on that solid: it goes whole with it."""
    return patch._replace(held=tuple(round(along, 3) for along in solid.volume_and_centre()[1]))


def modelled_on(solids, name):
    """The shapes of `modelled(name)`, a model made for `solids`: each part `<solid> <surface>` hangs on that solid and
    wears that surface."""
    solids = {solid.name: solid for solid in solids}
    near, *far = (
        [patch._replace(wears=patch.limb.rsplit(" ", 1)[1]) for patch in shape] for shape in modelled(name)
    )
    bearers = [patch.limb.rsplit(" ", 1)[0] for patch in near]
    if odd := sorted(solids.keys() ^ set(bearers)):
        sys.exit(f"{name}: {odd} are solids without a part of the model, or parts without a solid")
    return [[hung(patch, solids[bearer]) for patch, bearer in zip(near, bearers)], *far]


def leaning(prop, x, z):
    """The prop with everything `x` and `z` to a side for each metre up: its foot stays where it is, and
    level, so the ground holds it as it holds an upright one."""

    def moved(at):
        return at[0] + x * at[1], at[1], at[2] + z * at[1]

    def solid(one):
        return one._replace(
            grain=unit(moved(one.grain)), corners=[moved(corner) for corner in one.corners]
        )

    def patch(one):
        corners = [
            (moved(at), unit((n[0], n[1] - x * n[0] - z * n[2], n[2])), uv) for at, n, uv in one.corners
        ]
        held = moved(one.held) if isinstance(one.held, tuple) else one.held
        return one._replace(corners=corners, held=held)

    return prop._replace(
        solids=[solid(one) for one in prop.solids],
        near=[patch(one) for one in prop.near],
        far=[[patch(one) for one in shape] for shape in prop.far],
        wires=prop.wires and tuple((moved(at), moved(held)) for at, held in prop.wires),
    )


# ---- The files ----


class Look(NamedTuple):
    #: The wood's pack, a path under the asset root, and its tints, each `(value, "Label", "reason")`.
    pack: str
    foot_srgb: tuple
    top_srgb: tuple
    #: Of a prop with kites: their twig picture, a path as well, and its tint.
    twigs: tuple | None = None


class Surface(NamedTuple):
    """What some of a prop's patches wear."""

    #: A `Layer` or a `Sheet` of `assets/materials/visuals.ron`, and its tints as `Look` has them.
    visual: str
    foot_srgb: tuple
    top_srgb: tuple


class Prop(NamedTuple):
    id: str
    foundation_y_m: float
    attachment: str
    solids: list
    #: (one solid, another, the kind that holds them).
    joins: list
    #: Why the solids are cut where they are.
    lengths_why: str
    #: A `Look`, or each `Surface` by the name its patches wear.
    look: Look | dict
    #: Its patches as they look from close by.
    near: list
    #: The shapes that stand in for them farther away, each its patches, from the finest to the coarsest. The
    #: bake measures how far each strays from the near one, and the game picks by that.
    far: list
    #: Of a pole of a line, where wires hang: each place, and the point of a solid that what holds the wire there is
    #: fixed in; empty for one that has lost them all. None for what no wire runs to.
    wires: tuple | None = None
    #: Its twigs, `shapes.Kite`s, over every shape.
    kites: tuple = ()

    def patches(self):
        """Those of every shape."""
        return [patch for shape in (self.near, *self.far) for patch in shape]


def refuse_faults(prop):
    """What the bake, its tests or the game would refuse by name or place, said here before any of them
    runs."""
    solids = {solid.name: solid for solid in prop.solids}
    skins = {patch.limb for patch in prop.near if isinstance(patch.held, str)}
    wrong = [f"two solids are named {name!r}" for name in repeated(solid.name for solid in prop.solids)]
    wrong += [
        f"{name!r} has another patch beside its skin; make them one with `joined`"
        for name in repeated(patch.limb for patch in prop.near)
        if name in skins
    ]

    def in_none(place):
        return not any(
            all(dot(normal, place) <= out for normal, out in solid.planes()) for solid in prop.solids
        )

    for *parts, _ in prop.joins:
        wrong += [f"a join names {part!r}, and no solid is" for part in parts if part not in solids]
    for patch in prop.near:
        if isinstance(patch.held, str):
            if patch.limb != patch.held or patch.held not in solids:
                wrong.append(f"{patch.limb!r} is the skin of {patch.held!r}; name both as the solid is")
        elif in_none(patch.held):
            wrong.append(f"{patch.limb!r} hangs from {point(patch.held)}, which lies in no solid")
    wrong += [
        f"a wire is held at {point(held)}, which lies in no solid" for _, held in prop.wires or () if in_none(held)
    ]
    wrong += [
        f"{patch.limb!r} is flat and has no back; make it with `both_sides`"
        for patch in prop.patches()
        if not patch.lies and faces_one_way(patch)
    ]
    wrong += [
        f"{patch.limb!r}: a corner's picture is mirrored on one side alone, or a triangle has none; split it"
        for shape, least in ((prop.near, NEAR_PICTURE_MIN), *((far, FAR_PICTURE_MIN) for far in prop.far))
        for patch in shape
        if not pictured_one_way(patch, least)
    ]
    bodies = {solid.body: solid.name for solid in prop.solids if solid.body}
    of_one = [(bodies[solid.body], solid.name, None) for solid in prop.solids if solid.body]
    for group in joined_groups(solids, [*prop.joins, *of_one]):
        if min(corner[1] for name in group for corner in solids[name].corners) > prop.foundation_y_m + 1e-9:
            wrong.append(f"nothing holds up {', '.join(group)}: no join to what stands on the ground")
    if not isinstance(prop.look, Look):
        worn = {patch.wears for patch in prop.patches()}
        wrong += [f"a patch wears {name!r}, and no surface is" for name in worn - set(prop.look)]
        wrong += [f"nothing wears the surface {name!r}" for name in set(prop.look) - worn]
        wrong += [
            f"some of the surface {name!r} has shades and some none; give all of it `_SHADE`, or none"
            for name in repeated(name for name, _ in {(p.wears, bool(p.shades)) for p in prop.patches()})
        ]
        sides_m = sheet_sides_m()
        sides_m = {name: sides_m.get(surface.visual, math.inf) for name, surface in prop.look.items()}
        wrong += [
            f"{patch.limb!r} lies past the edge of the sheet {patch.wears!r}; place it from 0 to {side_m} m"
            for patch in prop.patches()
            if (side_m := sides_m.get(patch.wears, math.inf)) < math.inf
            and any(not 0 <= along <= side_m for *_, uv in patch.corners for along in rounded(uv))
        ]
        wrong += [
            f"{patch.limb!r} is a skin; hang it: only one pack of wood is cut open"
            for patch in prop.near
            if isinstance(patch.held, str)
        ]
    if wrong:
        sys.exit("\n".join(f"{prop.id}: {line}" for line in wrong))


#: The least area of its picture a triangle of a near and of a far shape spans, as a share of its own: the game's
#: `NEAR_SHARE_MIN` and `FAR_SHARE_MIN`.
NEAR_PICTURE_MIN, FAR_PICTURE_MIN = 0.01, 0.001


def sheet_sides_m():
    """How wide the picture of each sheet is, by its visual."""
    visuals = ron.load(REPO / "assets/materials/visuals.ron")["visuals"]
    sheets = {
        key: visual.args[0]
        for key, visual in visuals.items()
        if isinstance(visual, ron.Call) and visual.name == "Sheet"
    }
    return {key: sheet["side_m"][0] for key, sheet in sheets.items()}


def pictured(corners):
    """The picture's area over a triangle, as a share of its own: under 0 where it lies mirrored."""
    (a, _, (ua, va)), (b, _, (ub, vb)), (c, _, (uc, vc)) = corners
    across = cross(add(b, a, -1), add(c, a, -1))
    return ((uc - ua) * (vb - va) - (ub - ua) * (vc - va)) / math.sqrt(dot(across, across))


def pictured_one_way(patch, least):
    """Whether every triangle spans `least` of its area of the picture, and no corner has it mirrored on one side
    alone."""
    hands = {}
    for triangle in patch.triangles:
        share = pictured([patch.corners[k] for k in triangle])
        if abs(share) < least or any(hands.setdefault(k, share > 0) != (share > 0) for k in triangle):
            return False
    return True


def faces_one_way(patch):
    """Whether over half of a patch faces one way, with nothing of it to see from behind."""
    facing, area = (0.0, 0.0, 0.0), 0.0
    for face in patch.triangles:
        a, b, c = (patch.corners[k][0] for k in face)
        out = cross(add(b, a, -1), add(c, a, -1))
        facing, area = add(facing, out), area + steady.hypot(*out)
    return steady.hypot(*facing) > area / 2


def joined_groups(names, joins):
    """The names by what the joins hold together."""
    groups = [{name} for name in names]
    for one, other, _ in joins:
        met = [group for group in groups if {one, other} & group]
        groups = [group for group in groups if group not in met] + [set().union(*met)]
    return [sorted(group) for group in groups]


def repeated(names):
    names = list(names)
    return sorted({name for name in names if names.count(name) > 1})


def number(value, decimals):
    text = f"{value:.{decimals}f}".rstrip("0")
    text += "0" if text.endswith(".") else ""
    return "0.0" if float(text) == 0 else text


def point(values, decimals=DRAWN_DECIMALS):
    return "(" + ", ".join(number(v, decimals) for v in values) + ")"


def labelled(value, label, reason):
    return f'({value}, {label}("{reason}"))'


def run_of(grain):
    """The way a piece is laid seen from above, x and z: that of its grain, any for one that is plumb."""
    x, _, z = grain
    level = steady.hypot(x, z)
    return (1.0, 0.0) if level < 10**-SOLID_DECIMALS else (x / level, z / level)


def pieces_text(prop, script):
    lines = [
        f"// Written by {script}, with this prop's dressing. Change that script and run it again.",
        "Construction(",
        f'    id: "{prop.id}",',
        f"    foundation_y_m: {number(prop.foundation_y_m, 3)},",
        f'    foundation_attachment: "{prop.attachment}",',
        "    pieces: [",
    ]
    for solid in prop.solids:
        frame, pattern = "Upright", "Whole"
        if solid.matter in GRAINED:
            pitch = labelled(number(solid.length_m, 3), "Resolution", prop.lengths_why)
            wander = labelled("0.0", "Resolution", "the lowest length ends clear of the ground")
            frame = f"Grain({point(solid.grain, SOLID_DECIMALS)})"
            pattern = f"Lengths((pitch_m: {pitch}, wander: {wander}))"
        lines += [
            "        (",
            f'            name: "{solid.name}",',
            f'            part: "{solid.name}",',
            f'            component: "{solid.body or solid.name}",',
            f'            material: "{solid.matter}",',
            f"            surface_frame: {frame},",
            f"            run: {point(run_of(solid.grain), SOLID_DECIMALS)},",
            "            corners: [",
            *(f"                {point(at, SOLID_DECIMALS)}," for at in solid.corners),
            "            ],",
            "            faces: [",
            *(f"                {list(face)}," for face in solid.faces),
            "            ],",
            f"            pattern: {pattern},",
            "        ),",
        ]
    lines += ["    ],", "    joins: ["]
    lines += [f'        (parts: ("{a}", "{b}"), by: "{kind}"),' for a, b, kind in prop.joins]
    return "\n".join([*lines, "    ],", ")", ""])


def keyed(patches):
    """The patches by their limbs' names, those of one name numbered in turn."""
    names, out = [patch.limb for patch in patches], {}
    for k, patch in enumerate(patches):
        turn = names[: k + 1].count(patch.limb)
        out[patch.limb if names.count(patch.limb) == 1 else f"{patch.limb} {turn}"] = patch
    if len(out) < len(patches):
        sys.exit(f"a patch has the name that another gets by its number: {sorted(names)}")
    return out


def rounded(values, decimals=DRAWN_DECIMALS):
    return tuple(round(value, decimals) for value in values)


def drawn_file(prop):
    """The bytes of its shapes."""

    def shape(patches):
        return {
            name: shapes.Shape(
                [(rounded(at), rounded(normal, NORMAL_DECIMALS), rounded(uv)) for at, normal, uv in patch.corners],
                patch.triangles,
                patch.shades,
                patch.skies,
            )
            for name, patch in keyed(patches).items()
        }

    return shapes.write(shape(prop.near), [shape(far) for far in prop.far], prop.kites)


def dressing_text(prop, script):
    head = [
        f"// Written by {script}, with this prop's solids and shapes. Change that script and run it again.",
        "(",
        "    coats: [],",
    ]
    if prop.wires is not None:
        seats = (f"        (at: {point(at)}, held_by: {point(held)})," for at, held in prop.wires)
        head += ["    wires: Some([", *seats, "    ]),"] if prop.wires else ["    wires: Some([]),"]
    near = keyed(prop.near)
    if not isinstance(prop.look, Look):
        return "\n".join([*head, *laid_lines(prop, near), ")", ""])
    look = prop.look
    foot, top = (
        labelled(point(value), label, reason) for value, label, reason in (look.foot_srgb, look.top_srgb)
    )
    return "\n".join(
        [
            *head,
            "    crown: Limbs(",
            f'        bark: "{look.pack}",',
            f"        bark_foot_srgb: {foot},",
            f"        bark_top_srgb: {top},",
            "        near: {",
            *(
                f'            "{name}": {"Cut" if isinstance(p.held, str) else f"Hung({point(p.held)})"},'
                for name, p in near.items()
            ),
            "        },",
            *twig_lines(look.twigs),
            "    ),",
            ")",
            "",
        ]
    )


def twig_lines(twigs):
    if not twigs:
        return ["        twigs: None,"]
    picture, (value, label, reason) = twigs
    tint = labelled(point(value), label, reason)
    return ["        twigs: Some((", f'            picture: "{picture}",', f"            srgb: {tint},", "        )),"]


def laid_lines(prop, near):
    """The crown of a prop of several surfaces."""
    lines, far = ["    crown: Laid(", "        surfaces: ["], {}
    for name, patch in (named for shape in prop.far for named in keyed(shape).items()):
        if far.setdefault(name, patch).wears != patch.wears:
            sys.exit(f"{prop.id}: {name!r} wears one surface in one far shape and another in the next")
    for worn, surface in prop.look.items():
        lines += [
            "            (",
            f'                visual: "{surface.visual}",',
            f"                foot_srgb: {labelled(point(surface.foot_srgb[0]), *surface.foot_srgb[1:])},",
            f"                top_srgb: {labelled(point(surface.top_srgb[0]), *surface.top_srgb[1:])},",
            "                near: {",
            *(f'                    "{name}": {point(p.held)},' for name, p in near.items() if p.wears == worn),
            "                },",
            "                far: [",
            *(f'                    "{name}",' for name, p in far.items() if p.wears == worn),
            "                ],",
            "            ),",
        ]
    return [*lines, "        ],", "    ),"]


def files(prop, script):
    """Each file's place under the repository root, and its bytes."""
    refuse_faults(prop)
    return {
        f"tools/constructions/{prop.id}.pieces.ron": pieces_text(prop, script).encode(),
        f"tools/constructions/{prop.id}.drawn.glb": drawn_file(prop),
        f"assets/constructions/{prop.id}/{prop.id}.dressing.ron": dressing_text(prop, script).encode(),
    }


def main(props, script):
    """Writes the props' files, or with `--check` compares them; returns 1 where one is not what the script
    writes, for its exit."""
    asked = argparse.ArgumentParser(prog=script)
    asked.add_argument("--check", action="store_true", help="compare the files and write none")
    check, stale = asked.parse_args().check, False
    for prop in props:
        for place, data in files(prop, script).items():
            file = REPO / place
            if check:
                if not file.is_file() or file.read_bytes() != data:
                    stale = True
                    print(f"{place}: not what {script} writes; run it and bake again")
            else:
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_bytes(data)
        near, *far = (sum(len(patch.triangles) for patch in shape) for shape in (prop.near, *prop.far))
        print(f"{prop.id}: {near} triangles near, far {', '.join(map(str, far)) or 'none'}")
    return 1 if stale else 0
