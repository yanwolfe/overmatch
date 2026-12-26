"""Export and measure the far shapes a tank's `.blend` declares, inside Blender.

    blender -b --factory-startup --python scripts/tank/far_shapes.py -- \
        --blend <model.blend> --glb <candidate.glb> --out <dir>

NOT AN ENTRY POINT ANYONE RUNS. `scripts/tank/build.py` drives it, over the candidate the door just
certified, and reads what it writes: a glb for each near primitive that has a far shape, and
`far_shapes.json`, which names it by the primitive's chain.

A FAR SHAPE IS DECLARED, never found by its name: the near mesh carries the custom property
`far_shape`, a pointer to the mesh drawn in its place far away. That mesh stands in a scene of its
own, for the export takes the active scene alone, on an object that only places it on the bench:
what ships is the mesh about its own origin. It is a simpler object, made by the tank's own
script or by hand: nothing here reduces, mends or judges it by eye.

THE SEAM IS THE PRIMITIVE (ADR 0035). A far shape wears its near mesh's materials, no more and no
fewer, and each primitive gets the faces of its own material. Its deviation is measured on the
shipped bytes, both ways, by `measure.certified_deviation`: what the far shape leaves out counts by
its distance from what is left.
"""

import argparse
import json
import os
import sys
import traceback

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "lod"))

import bmesh  # noqa: E402
import bpy  # noqa: E402
from mathutils import Matrix  # noqa: E402

import measure as M  # noqa: E402
import report  # noqa: E402
import trio as TRIO  # noqa: E402

#: The custom property of a near mesh that points to its far mesh.
FAR_SHAPE = "far_shape"


def declared(scene):
    """`[(near mesh, far mesh)]` over the meshes the scene draws, by the near mesh's name."""
    near = {obj.data.name: obj.data for obj in scene.objects if obj.type == "MESH"}
    pairs = []
    for name in sorted(near):
        if FAR_SHAPE not in near[name]:
            continue
        far = near[name][FAR_SHAPE]
        # Blender empties the pointer and keeps the property when the mesh it names is deleted.
        if not isinstance(far, bpy.types.Mesh):
            raise M.Refusal("far-shape-not-a-mesh", f"{name}'s {FAR_SHAPE} points to {far!r}: "
                                                    f"point it to a mesh, or delete the property")
        if far.name in near:
            raise M.Refusal("far-shape-drawn", f"{far.name}, the far shape of {name}, is drawn in "
                                               f"the game's scene {scene.name} as well: move its "
                                               f"object to a scene of its own")
        for obj in bpy.data.objects:
            if obj.data == far and (
                    len(obj.modifiers) or obj.matrix_basis.to_3x3() != Matrix.Identity(3)):
                raise M.Refusal("far-shape-unapplied", f"{far.name}, the far shape of {name}, "
                                                       f"stands on {obj.name}, which modifies, "
                                                       f"scales or turns it: apply that to the mesh")
        pairs.append((near[name], far))
    return pairs


def worn(mesh):
    """The names of the materials the mesh's faces wear."""
    slots = [material.name if material else None for material in mesh.materials] or [None]
    return {slots[polygon.material_index] for polygon in mesh.polygons}


def faces_of(mesh, material):
    """A copy of `mesh` in triangles, holding the faces that wear `material`."""
    slots = [slot.name if slot else None for slot in mesh.materials] or [None]
    copy = mesh.copy()
    work = bmesh.new()
    work.from_mesh(copy)
    bmesh.ops.delete(
        work, geom=[face for face in work.faces if slots[face.material_index] != material],
        context="FACES",
    )
    # The exporter works out no tangents over a face of more than four corners, and leaves them out.
    bmesh.ops.triangulate(work, faces=work.faces)
    for face in work.faces:
        face.material_index = 0
    work.to_mesh(copy)
    work.free()
    return copy


def write_glb(mesh, path):
    """Export one mesh alone. It carries no material, for it wears the near primitive's in the game,
    and it carries its tangents: the loader works out missing ones by itself, and what is measured
    here has to be what is drawn."""
    mesh.materials.clear()
    obj = bpy.data.objects.new(mesh.name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    obj.select_set(True)
    done = bpy.ops.export_scene.gltf(
        filepath=path, export_format="GLB", use_selection=True, export_materials="NONE",
        export_normals=True, export_texcoords=True, export_tangents=True,
    )
    assert "FINISHED" in done, f"export_scene.gltf returned {done} for {path}"
    bpy.data.objects.remove(obj)


def measured(near, far, material, chain, path):
    """The faces of `far` that wear `material`, exported to `path` and measured against `near`:
    `(deviation in mm, origin radius in m)`."""
    mesh = faces_of(far, material)
    write_glb(mesh, path)
    bpy.data.meshes.remove(mesh)
    shipped = M.from_glb(path, chain)
    faults = shipped.faults()
    if shipped.tri_count >= near.tri_count:
        faults.append(f"{shipped.tri_count} triangle(s) against the near primitive's "
                      f"{near.tri_count}: it saves nothing")
    if faults:
        raise M.Refusal("far-shape", f"{far.name} for {chain}: " + "; ".join(faults))
    deviation = M.certified_deviation(near, shipped)
    print(f"  {chain}: {near.tri_count} -> {shipped.tri_count} tris, {shipped.vert_count} verts, "
          f"dev {deviation:.3f} mm", flush=True)
    return deviation, max(near.origin_radius, shipped.origin_radius)


def export(near_name, far, rows, gltf, binary, out):
    """One near mesh's far shape, a primitive at a time, as rows of `TRIO.FAR_LIST`. All of them carry
    the largest of their deviations and of their radii, so that the object changes at one distance."""
    materials = gltf.get("materials", [])
    primitives = gltf["meshes"][rows[0]["mesh_index"]]["primitives"]
    names = [materials[p["material"]]["name"] if "material" in p else None for p in primitives]
    if worn(far) != set(names) or len(set(names)) != len(names):
        raise M.Refusal(
            "far-shape-materials",
            f"{far.name} wears {sorted(map(str, worn(far)))} and {near_name} {list(map(str, names))}"
            f"; a far shape wears its near mesh's materials, each in one primitive",
        )
    made = {}
    for row in rows:
        chain = row["chain"]
        if "digest" not in row:
            raise M.Refusal("far-shape-near", f"{chain} cannot be measured: {row['refusal']}")
        near = TRIO.primitive_surface(gltf, binary, row["mesh_index"], row["primitive"], chain)
        # By its place in the candidate: a mesh's name may hold what a file's may not.
        glb = f"{row['mesh_index']}_{row['primitive']}.glb"
        made[chain] = glb, *measured(
            near, far, names[row["primitive"]], chain, os.path.join(out, glb)
        )
    deviation, radius = (round(max(row[i] for row in made.values()), 6) for i in (1, 2))
    return {chain: {"glb": glb, "deviation_mm": deviation, "radius_m": radius}
            for chain, (glb, _, _) in made.items()}


def refuse_half_a_pair(rows, declaring):
    """Two equal parts of which one declares a far shape would be drawn unlike side by side."""
    geometry = {name: [row.get("digest") for row in of_mesh] for name, of_mesh in rows.items()}
    for name in sorted(set(rows) - set(declaring)):
        for twin in declaring:
            if geometry[name] == geometry[twin]:
                raise M.Refusal("far-shape-half", f"{name} has the geometry of {twin} and not its "
                                                  f"{FAR_SHAPE}: declare it on both, or let the "
                                                  f"two share one mesh")


def main(argv):
    parser = argparse.ArgumentParser(prog="far_shapes.py", allow_abbrev=False)
    parser.add_argument("--blend", required=True, help="the model whose near meshes declare them")
    parser.add_argument("--glb", required=True, help="the certified candidate they are measured on")
    parser.add_argument("--out", required=True, help="where the glbs and their list land")
    arguments = parser.parse_args(argv)

    with open(arguments.glb, "rb") as handle:
        gltf, binary = M.glb_chunks_from_bytes(handle.read(), arguments.glb)
    rows = {}
    for row in TRIO.census(gltf, binary):
        rows.setdefault(row["chain"].rsplit("#", 1)[0], []).append(row)
    bpy.ops.wm.open_mainfile(filepath=arguments.blend, load_ui=False)
    pairs = [(near.name, far) for near, far in declared(bpy.context.scene)]
    # The exporter writes every scene of the file: each far shape leaves alone, from an empty one.
    for scene in [scene for scene in bpy.data.scenes if scene != bpy.context.scene]:
        bpy.data.scenes.remove(scene)
    bpy.data.batch_remove(list(bpy.data.objects))
    os.makedirs(arguments.out, exist_ok=True)
    shapes = {}
    for near_name, far in pairs:
        if near_name not in rows:
            raise M.Refusal("far-shape-near", f"the candidate holds no mesh called {near_name}")
        shapes.update(export(near_name, far, rows[near_name], gltf, binary, arguments.out))
    refuse_half_a_pair(rows, [near_name for near_name, _ in pairs])
    with open(os.path.join(arguments.out, TRIO.FAR_LIST), "w", encoding="utf-8") as handle:
        json.dump(shapes, handle, indent=2, allow_nan=False)
    print(f"far shapes: {len(pairs)} mesh(es) declare one", flush=True)
    return 0


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    try:
        code = main(argv)
    except M.Refusal as exc:
        print(f"\nFAR SHAPE REFUSED [{exc.reason}] {exc.detail}", file=sys.stderr)
        report.refusal_text(f"FAR SHAPE REFUSED [{exc.reason}] {exc.detail}")
        sys.stderr.flush()
        sys.stdout.flush()
        os._exit(2)
    except BaseException:
        traceback.print_exc()
        report.refusal_text(traceback.format_exc())
        sys.stdout.flush()
        sys.stderr.flush()
        os._exit(1)
    print("FAR-SHAPES-OK")
    sys.stdout.flush()
    os._exit(code)
