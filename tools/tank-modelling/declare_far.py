"""Give a tank's `.blend` its far shapes:

    bl.sh tools/tank-modelling/declare_far.py <model.blend> <shapes.py> <out.blend>

`shapes.py` is the tank's own script, plain Python. Its FAR is {near mesh: {material: (corners, faces)}}, in millimetres
about the near mesh's origin and along its axes, every body closed and every face outward.
Each far mesh is called <near mesh>_Far and stands in the scene Far_Shapes; the near mesh points to it by the property
`far_shape`, which is all the build reads (scripts/tank/far_shapes.py). Existing far shapes of the same meshes are replaced.
"""
import runpy
import sys
from math import radians
from pathlib import Path

import bpy
from mathutils import Vector

SCENE, PROPERTY = 'Far_Shapes', 'far_shape'
SHARP = radians(32)                              # an edge this sharp is drawn as an edge
# One projection for a whole mesh, along a direction few faces look across: no seams, and no triangle without area.
ALONG = Vector((.36, .48, .8)).normalized(); U = ALONG.cross((0, 0, 1)).normalized(); V = ALONG.cross(U)


def far_mesh(name, parts, near):
    corners, faces, wears = [], [], []
    for slot, (material, (v, f)) in enumerate(parts.items()):
        faces += [tuple(i + len(corners) for i in face) for face in f]; wears += [slot] * len(f)
        corners += [Vector(c) / 1000 for c in v]
    mesh = bpy.data.meshes.new(name); mesh.from_pydata(corners, [], faces)
    worn = {m.name: m for m in near.materials}
    for material in parts: mesh.materials.append(worn[material])
    mesh.polygons.foreach_set('material_index', wears)
    mesh.shade_smooth(); mesh.set_sharp_from_angle(angle=SHARP)
    uv = mesh.uv_layers.new(name='UVMap').uv
    uv.foreach_set('vector', [q for loop in mesh.loops for p in [mesh.vertices[loop.vertex_index].co] for q in (p.dot(U), p.dot(V))])
    assert not mesh.validate(), f'{name}: Blender had to repair it'
    return mesh


def main(source, shapes, out):
    sys.path.insert(0, str(Path(shapes).resolve().parent)); sys.dont_write_bytecode = True
    far = runpy.run_path(shapes)['FAR']
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.open_mainfile(filepath=source, load_ui=False)
    game = bpy.context.scene; assert game.name != SCENE, 'the game scene must be the active one'
    workbench = bpy.data.scenes.get(SCENE) or bpy.data.scenes.new(SCENE)
    for name, parts in far.items():
        near = bpy.data.meshes[name]; called = name + '_Far'
        assert any(o.data == near for o in game.objects), f'{name} is not drawn in {game.name}'
        old = bpy.data.meshes.get(called); mesh = far_mesh(called, parts, near); near[PROPERTY] = mesh
        if old:  # another near mesh may point to it too: every pointer and object moves to the new one
            old.user_remap(mesh); bpy.data.meshes.remove(old); mesh.name = called
        if not any(o.data == mesh for o in workbench.objects):
            workbench.collection.objects.link(bpy.data.objects.new(called, mesh))
        print('FAR', called, {m: sum(len(f) - 2 for f in p[1]) for m, p in parts.items()}, 'triangles; near', sum(len(p.vertices) - 2 for p in near.polygons))
    assert bpy.context.scene == game
    bpy.ops.wm.save_as_mainfile(filepath=out, compress=True, relative_remap=True); print('SAVED', out)


main(*sys.argv[sys.argv.index('--') + 1:])
