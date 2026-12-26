"""Export and measure the far shapes a tank's `.blend` declares, inside Blender.

    blender -b --factory-startup --python scripts/tank/far_shapes.py -- \
        --blend <model.blend> --glb <candidate.glb> --out <dir>

NOT AN ENTRY POINT ANYONE RUNS. `scripts/tank/build.py` drives it, over the candidate the door just
certified, and reads what it writes: per source-geometry digest one directory, holding the far
shape's glb and its record, named and laid out as `chains.py` lays out a chain.

A FAR SHAPE IS DECLARED, never found by its name: the near mesh carries the custom property
`far_shape`, a pointer to the mesh drawn in its place far away. That mesh stands in a scene of its
own, for the export takes the active scene alone. It is a simpler object, made by the tank's own
script or by hand: nothing here reduces, mends or judges it by eye.

THE SEAM IS THE PRIMITIVE (ADR 0035). A far shape wears its near mesh's materials, no more and no
fewer, and each primitive gets the faces of its own material. A primitive's deviation is measured on
the shipped bytes, both ways, by `measure.certified_deviation`; parts it leaves out are priced by
their distance from what is left, so the part count is not asked.
"""

import argparse
import os
import sys
import traceback

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "lod"))

import bmesh  # noqa: E402
import bpy  # noqa: E402

import chains as CHAINS  # noqa: E402
import config as CONFIG  # noqa: E402
import generate as GEN  # noqa: E402
import measure as M  # noqa: E402
import report  # noqa: E402
import trio as TRIO  # noqa: E402

#: The custom property of a near mesh that points to its far mesh.
FAR_SHAPE = "far_shape"

#: The gates of a far shape: every structural one but the part count.
GATES = {**CONFIG.GATES, "components_must_match": False}


def declared(scene):
    """`[(near mesh, far mesh)]` over the meshes the scene draws, by the near mesh's name."""
    near = {obj.data.name: obj.data for obj in scene.objects if obj.type == "MESH"}
    pairs = []
    for name in sorted(near):
        far = near[name].get(FAR_SHAPE)
        if far is None:
            continue
        if not isinstance(far, bpy.types.Mesh):
            raise M.Refusal("far-shape-not-a-mesh", f"{name}'s {FAR_SHAPE} points to {far!r}")
        if far == near[name]:
            raise M.Refusal("far-shape-is-near", f"{name} names itself as its {FAR_SHAPE}")
        pairs.append((near[name], far))
    return pairs


def worn(mesh):
    """The names of the materials the mesh's faces wear."""
    slots = [material.name if material else None for material in mesh.materials] or [None]
    return {slots[polygon.material_index] for polygon in mesh.polygons}


def faces_of(mesh, material, name):
    """A copy of `mesh` in triangles, holding the faces that wear `material`."""
    slots = [slot.name if slot else None for slot in mesh.materials] or [None]
    copy = mesh.copy()
    copy.name = name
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


def level(digest, far, material, source, chain, out):
    """One primitive's far shape, exported and measured: `(directory, record)`."""
    directory = os.path.join(out, digest)
    if os.path.exists(directory):
        raise M.Refusal("far-shape-twice", f"{chain} has the triangles of another mesh that declares "
                                           f"a far shape; let the two objects share one mesh")
    os.makedirs(directory)
    node = CHAINS.rung_node_name(digest, 1)
    path = os.path.join(directory, "rung1.glb")
    mesh = faces_of(far, material, node)
    # Until this, the view layer lists an object removed before as None, and the export stops on it.
    bpy.context.view_layer.update()
    GEN.write_level_glb(mesh, node, path)
    bpy.data.meshes.remove(mesh)

    shipped = M.from_glb(path, None, chain)
    validity, near_validity = shipped.validity(), source.validity()
    failures = M.validity_gate_failures(validity, near_validity, GATES)
    if shipped.tri_count >= source.tri_count:
        failures.append(f"{shipped.tri_count} triangle(s) against the near primitive's "
                        f"{source.tri_count}: it saves nothing")
    if failures:
        raise M.Refusal("far-shape", f"{far.name} for {chain}: " + "; ".join(failures))
    deviation = M.certified_deviation(
        source, shipped, GATES["deviation_tol_m"], GATES["deviation_max_nodes_certify"],
        rel_tol=GATES["deviation_rel_tol_certify"],
    )["mm_upper"]
    CHAINS.log(f"  {chain}: {source.tri_count} -> {shipped.tri_count} tris, "
               f"{shipped.vert_count} verts, dev {deviation:.3f} mm")
    return directory, {
        "digest": digest,
        "source": {"tris": source.tri_count, "origin_radius_m": near_validity["origin_radius_m"]},
        "rungs": [{
            "rung": 1, "glb": os.path.basename(path), "sha256": GEN.sha256_file(path),
            "tris": shipped.tri_count, "verts": shipped.vert_count, "deviation_mm": deviation,
            "origin_radius_m": validity["origin_radius_m"],
        }],
    }


def export(near_name, far, rows, gltf, binary, out):
    """One near mesh's far shape: a glb and a record for each of its primitives, all carrying the
    largest of their deviations, so that the object changes as one."""
    materials = gltf.get("materials", [])
    primitives = gltf["meshes"][rows[0]["mesh_index"]]["primitives"]
    names = [materials[p["material"]]["name"] if "material" in p else None for p in primitives]
    if worn(far) != set(names) or len(set(names)) != len(names):
        raise M.Refusal(
            "far-shape-materials",
            f"{far.name} wears {sorted(map(str, worn(far)))} and {near_name} {list(map(str, names))}"
            f"; a far shape wears its near mesh's materials, each in one primitive",
        )
    written = []
    for row in rows:
        if "digest" not in row:
            raise M.Refusal("far-shape-near", f"{row['chain']} cannot be measured: {row['refusal']}")
        source = TRIO.primitive_surface(
            gltf, binary, row["mesh_index"], row["primitive"], row["chain"]
        )
        written.append(
            level(row["digest"], far, names[row["primitive"]], source, row["chain"], out)
        )
    largest = round(max(record["rungs"][0]["deviation_mm"] for _, record in written), 6)
    for directory, record in written:
        record["rungs"][0]["deviation_mm"] = largest
        CHAINS.write_record(os.path.join(directory, CHAINS.RECORD), record)


def main(argv):
    parser = argparse.ArgumentParser(prog="far_shapes.py", allow_abbrev=False)
    parser.add_argument("--blend", required=True, help="the model whose near meshes declare them")
    parser.add_argument("--glb", required=True, help="the certified candidate they are measured on")
    parser.add_argument("--out", required=True, help="where the glbs and their records land")
    arguments = parser.parse_args(argv)

    GEN.assert_toolchain()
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
    for near_name, far in pairs:
        if near_name not in rows:
            raise M.Refusal("far-shape-near", f"the candidate holds no mesh called {near_name}")
        export(near_name, far, rows[near_name], gltf, binary, arguments.out)
    CHAINS.log(f"far shapes: {len(pairs)} mesh(es) declare one")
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
