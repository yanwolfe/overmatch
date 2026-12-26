"""The measuring behind the far shapes: every refusal fires, and every bound is a bound.

    python3 scripts/lod/test_refusals.py

The refusals only fire on an asset nobody has authored yet, so they are exercised here against
synthetic GLBs built byte by byte. numpy only, no Blender, which is why this suite runs on every
push; `.agents/blender/test_far_shapes.py` drives the measure through Blender's own BVH.
"""

import json
import math
import os
import struct
import sys
import tempfile
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import measure as M  # noqa: E402


def build_glb(path, positions, indices, normals=None, uvs=None, extra_attrs=None,
              primitives=None, targets=None, mode=4, indexed=True, mesh_count=1,
              tangents=None, node_name=None):
    """A minimal, valid glb carrying exactly what the caller asked for. Handwritten on purpose."""
    positions = np.asarray(positions, dtype=np.float32)
    indices = np.asarray(indices, dtype=np.uint32).reshape(-1)
    normals = np.asarray(
        normals if normals is not None else np.tile([0.0, 0.0, 1.0], (len(positions), 1)),
        dtype=np.float32,
    )
    uvs = np.asarray(
        uvs if uvs is not None else np.tile([0.0, 0.0], (len(positions), 1)), dtype=np.float32
    )

    blobs, views, accessors = [], [], []
    offset = 0

    def add(array, kind, component, count, minmax=False):
        nonlocal offset
        raw = array.tobytes()
        pad = (-len(raw)) % 4
        blobs.append(raw + b"\x00" * pad)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(raw)})
        offset += len(raw) + pad
        accessor = {"bufferView": len(views) - 1, "componentType": component,
                    "count": count, "type": kind}
        if minmax:
            accessor["min"] = [float(v) for v in array.min(axis=0)]
            accessor["max"] = [float(v) for v in array.max(axis=0)]
        accessors.append(accessor)
        return len(accessors) - 1

    index_accessor = add(indices, "SCALAR", 5125, len(indices))
    position_accessor = add(positions, "VEC3", 5126, len(positions), minmax=True)
    normal_accessor = add(normals, "VEC3", 5126, len(normals))
    uv_accessor = add(uvs, "VEC2", 5126, len(uvs))

    attributes = {"POSITION": position_accessor, "NORMAL": normal_accessor,
                  "TEXCOORD_0": uv_accessor}
    if tangents is not None:
        tangents = np.asarray(tangents, dtype=np.float32)
        attributes["TANGENT"] = add(tangents, "VEC4", 5126, len(tangents))
    if extra_attrs:
        for name in extra_attrs:
            attributes[name] = uv_accessor
    primitive = {"attributes": attributes, "mode": mode}
    if indexed:
        primitive["indices"] = index_accessor
    if targets:
        primitive["targets"] = targets
    prims = primitives if primitives is not None else [primitive]

    meshes = [{"name": f"M{i}", "primitives": prims} for i in range(mesh_count)]
    gltf = {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": list(range(mesh_count))}],
        "nodes": [{"name": node_name or f"Node{i}", "mesh": i} for i in range(mesh_count)],
        "meshes": meshes,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": offset}],
    }
    binary = b"".join(blobs)
    text = json.dumps(gltf).encode()
    text += b" " * ((-len(text)) % 4)
    total = 12 + 8 + len(text) + 8 + len(binary)
    with open(path, "wb") as handle:
        handle.write(struct.pack("<4sII", b"glTF", 2, total))
        handle.write(struct.pack("<II", len(text), 0x4E4F534A))
        handle.write(text)
        handle.write(struct.pack("<II", len(binary), 0x004E4942))
        handle.write(binary)
    return path


#: A unit square as two triangles, in the XY plane, with a sane UV layout.
SQUARE_POS = [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0]]
SQUARE_IDX = [0, 1, 2, 0, 2, 3]
SQUARE_UV = [[0, 0], [1, 0], [1, 1], [0, 1]]


class RefusalTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="lod-refusal-")

    def path(self, name):
        return os.path.join(self.dir, name)

    def refusal_from(self, path):
        with self.assertRaises(M.Refusal) as caught:
            M.from_glb(path)
        return caught.exception.reason

    def test_a_skinned_mesh_is_refused_by_name(self):
        p = build_glb(self.path("skin.glb"), SQUARE_POS, SQUARE_IDX, uvs=SQUARE_UV,
                      extra_attrs=["JOINTS_0"])
        self.assertEqual(self.refusal_from(p), "skinned-mesh")

    def test_a_morph_target_mesh_is_refused_by_name(self):
        p = build_glb(self.path("morph.glb"), SQUARE_POS, SQUARE_IDX, uvs=SQUARE_UV,
                      targets=[{"POSITION": 1}])
        self.assertEqual(self.refusal_from(p), "morph-mesh")

    def test_a_multi_primitive_mesh_is_refused_by_name(self):
        base = {"attributes": {"POSITION": 1, "NORMAL": 2, "TEXCOORD_0": 3},
                "indices": 0, "mode": 4}
        p = build_glb(self.path("multi.glb"), SQUARE_POS, SQUARE_IDX, uvs=SQUARE_UV,
                      primitives=[dict(base), dict(base)])
        self.assertEqual(self.refusal_from(p), "multi-primitive-mesh")

    def test_a_multi_mesh_glb_is_refused_by_name(self):
        p = build_glb(self.path("many.glb"), SQUARE_POS, SQUARE_IDX, uvs=SQUARE_UV, mesh_count=2)
        self.assertEqual(self.refusal_from(p), "multi-mesh-glb")

    def test_a_non_indexed_primitive_is_refused_by_name(self):
        p = build_glb(self.path("noidx.glb"), SQUARE_POS, SQUARE_IDX, uvs=SQUARE_UV, indexed=False)
        self.assertEqual(self.refusal_from(p), "non-indexed-primitive")

    def test_a_non_triangle_mode_is_refused_by_name(self):
        p = build_glb(self.path("strip.glb"), SQUARE_POS, SQUARE_IDX, uvs=SQUARE_UV, mode=5)
        self.assertEqual(self.refusal_from(p), "not-triangles")

    def test_a_file_that_is_not_a_glb_is_refused_by_name(self):
        p = self.path("nope.glb")
        with open(p, "wb") as handle:
            handle.write(b"not a glb at all, really")
        self.assertEqual(self.refusal_from(p), "not-a-glb")


class DecodeTests(unittest.TestCase):
    """The decode itself — the step every gate's number depends on being right."""

    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="lod-decode-")

    def test_the_decode_undoes_the_y_up_conversion(self):
        """glTF is Y-up; the source lives in Blender's Z-up. Measuring across that is a hull-sized lie."""
        blender = np.array([[1.0, 2.0, 3.0]])
        gltf = np.array([[1.0, 3.0, -2.0]])  # what the exporter writes for that point
        np.testing.assert_allclose(M.gltf_to_blender(gltf), blender)

    def test_positions_survive_the_round_trip(self):
        path = build_glb(os.path.join(self.dir, "sq.glb"), SQUARE_POS, SQUARE_IDX, uvs=SQUARE_UV)
        surface = M.from_glb(path)
        self.assertEqual(surface.tri_count, 2)
        self.assertEqual(surface.vert_count, 4)
        # the square is 1 x 1 in glTF XY, which is Blender XZ after the conversion
        self.assertAlmostEqual(surface.diagonal, float(np.sqrt(2.0)), places=6)


class SurfaceTests(unittest.TestCase):
    """What a surface says of itself: the faults a distance cannot see, its reach, its identity."""

    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="lod-surface-")

    def surface(self, name, positions, indices, uvs):
        return M.from_glb(build_glb(os.path.join(self.dir, name), positions, indices, uvs=uvs))

    def test_each_fault_is_named_and_a_sound_surface_has_none(self):
        """Each of these measures as close to the near shape as a sound one would, and draws wrong:
        flickering, torn, or gone."""
        nan = [[0, 0, 0], [1, 0, 0], [float("nan"), 1, 0], [0, 1, 0]]
        # At the floor's scale a needle has a real area and stays; a point's worth of area does not.
        needle = SQUARE_POS + [[2, 0, 0], [3, 0, 0], [2.5, 1.0e-6, 0]]
        speck = SQUARE_POS + [[2, 0, 0], [2.000001, 0, 0], [2, 1.0e-6, 0]]
        cube = [[x, y, z] for x in (0, 1) for y in (0, 1) for z in (0, 1)]
        out = [i for a, b, c, d in ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6),
                                    (0, 2, 6, 4), (1, 5, 7, 3)) for i in (a, b, c, a, c, d)]
        beside = cube + [[x / 4 + 2, y / 4, z / 4] for x, y, z in cube]
        for name, positions, indices, expected in (
            ("sound", SQUARE_POS, SQUARE_IDX, []),
            ("cube", cube, out, []),
            ("inside out", cube, out[::-1], ["inside out"]),
            ("a small one of two", beside, out + [8 + i for i in out[::-1]], ["1 closed part"]),
            ("needle", needle, SQUARE_IDX + [4, 5, 6], []),
            ("twice", needle, SQUARE_IDX + [4, 5, 6, 4, 6, 5], ["duplicate face"]),
            ("inward", SQUARE_POS, [0, 1, 2, 0, 3, 2], ["faces inward"]),
            ("not a number", nan, SQUARE_IDX, ["non-finite"]),
            ("speck", speck, SQUARE_IDX + [4, 5, 6], ["without area"]),
        ):
            with self.subTest(name):
                uvs = [[0.0, 0.0]] * len(positions)
                faults = self.surface(name + ".glb", positions, indices, uvs).faults()
                self.assertEqual(len(faults), len(expected), faults)
                for fault, words in zip(faults, expected):
                    self.assertIn(words, fault)

    def test_the_origin_radius_is_measured_from_the_origin_not_the_box_centre(self):
        """The game measures a switch distance to the entity's ORIGIN; a part that stands off it
        would otherwise change while its near side is closer than the certificate says."""
        positions = [[1, 0, 0], [3, 0, 0], [3, 4, 0], [1, 4, 0]]
        surface = self.surface("offcentre.glb", positions, SQUARE_IDX, SQUARE_UV)
        # glTF (x, y, z) decodes to Blender (x, -z, y): the far corner is (3, 0, 4), |.| = 5.
        self.assertAlmostEqual(surface.origin_radius, 5.0, places=6)

    def test_the_digest_separates_meshes_that_differ_only_in_uv(self):
        """Two meshes that differ only in a UV are two meshes: under one key the far shape of one
        would be drawn for both."""
        good = self.surface("uv_good.glb", SQUARE_POS, SQUARE_IDX, SQUARE_UV)
        collapsed = self.surface(
            "uv_collapsed.glb", SQUARE_POS, SQUARE_IDX, [[0, 0], [0, 0], [0, 0], [0, 0]]
        )
        self.assertNotEqual(good.digest(), collapsed.digest())

    def test_the_digest_separates_meshes_that_differ_only_in_winding(self):
        good = self.surface("wind_good.glb", SQUARE_POS, [0, 1, 2, 0, 2, 3], SQUARE_UV)
        flipped = self.surface("wind_flipped.glb", SQUARE_POS, [0, 1, 2, 0, 3, 2], SQUARE_UV)
        self.assertNotEqual(good.digest(), flipped.digest())

    def test_the_digest_separates_meshes_that_differ_only_in_normals(self):
        normals = [[0, 0, 1]] * 4
        tilted = [[0, 0.5, 0.866]] * 4
        a = M.from_glb(build_glb(os.path.join(self.dir, "n_a.glb"), SQUARE_POS, SQUARE_IDX,
                                 normals=normals, uvs=SQUARE_UV))
        b = M.from_glb(build_glb(os.path.join(self.dir, "n_b.glb"), SQUARE_POS, SQUARE_IDX,
                                 normals=tilted, uvs=SQUARE_UV))
        self.assertNotEqual(a.digest(), b.digest())

    def test_the_digest_ignores_index_order_but_not_geometry(self):
        """The key is the mesh's and not the file's: a serializer may list a corner first at will."""
        a = self.surface("d1.glb", SQUARE_POS, SQUARE_IDX, SQUARE_UV)
        b = self.surface("d2.glb", SQUARE_POS, [2, 0, 1, 0, 2, 3], SQUARE_UV)
        moved = [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0.05]]
        c = self.surface("d3.glb", moved, SQUARE_IDX, SQUARE_UV)
        self.assertEqual(a.digest(), b.digest())
        self.assertNotEqual(a.digest(), c.digest())


class BranchAndBoundTests(unittest.TestCase):
    """The bracket, driven with a synthetic field whose true maximum is known independently.

    THIS IS THE TEST THAT WAS MISSING, and its absence is why the bug survived: the only way to call
    the bound was through a mesh pair whose true worst case nobody knew, so "the upper bound" could
    be anything and every number still looked plausible. An adversarial review found it by probing
    with a 1-Lipschitz field that has an INTERIOR maximum — a maximum at no vertex, which is exactly
    the case a corner-sampled search can miss and the covering-radius bound exists to cover.
    """

    @staticmethod
    def cone(peak, height):
        """d(p) = max(0, height - |p - peak|). 1-Lipschitz, maximum `height`, attained only at peak.

        Returns the loop's `(distance, tag)` pair. The tag is what a BVH probe would answer with the
        triangle it hit; a synthetic field has no triangles, so it answers -1 and the default
        covering-radius bound is the only one available — which is exactly the configuration that
        makes this test a test OF THE LOOP rather than of the bound beside it.
        """
        peak = np.asarray(peak, dtype=np.float64)

        def probe(_key, point):
            return max(0.0, height - float(np.linalg.norm(np.asarray(point) - peak))), -1

        return probe

    def seeds_for(self, corners, probe):
        return (
            np.array([corners]),
            np.array([[probe(i, corners[i])[0] for i in range(3)]]),
            np.array([[-1, -1, -1]]),
        )

    def test_the_upper_bound_brackets_an_interior_maximum(self):
        corners = (
            np.array([0.0, 0.0, 0.0]), np.array([1.0, 0.0, 0.0]), np.array([0.0, 1.0, 0.0])
        )
        truth = 0.4
        probe = self.cone((0.3, 0.3, 0.0), truth)
        lower, upper = M.branch_and_bound(
            *self.seeds_for(corners, probe), probe,
            tol=1e-4, max_nodes=20000, rel_tol=0.0,
        )
        self.assertLessEqual(lower, truth + 1e-9, "the sampled lower bound cannot exceed the truth")
        self.assertGreaterEqual(
            upper, truth - 1e-9,
            f"upper bound {upper} is BELOW the true maximum {truth} — it is not an upper bound",
        )

    def test_a_starved_search_still_returns_a_true_upper_bound(self):
        """Cut off at one node, the bracket must be wide and honest rather than narrow and wrong."""
        corners = (
            np.array([0.0, 0.0, 0.0]), np.array([1.0, 0.0, 0.0]), np.array([0.0, 1.0, 0.0])
        )
        truth = 0.4
        probe = self.cone((0.3, 0.3, 0.0), truth)
        lower, upper = M.branch_and_bound(
            *self.seeds_for(corners, probe), probe,
            tol=1e-4, max_nodes=1, rel_tol=0.0,
        )
        self.assertLessEqual(lower, truth)
        self.assertGreaterEqual(upper, truth)

    def test_pruned_patches_are_folded_into_the_upper_bound(self):
        """A tolerance that prunes everything must widen the bound, not silently discard it.

        With a tolerance far larger than the answer, every child is pruned on its first expansion.
        The returned upper bound must still cover the truth — the old code returned `best` here,
        which is the sampled maximum and nothing more.
        """
        corners = (
            np.array([0.0, 0.0, 0.0]), np.array([1.0, 0.0, 0.0]), np.array([0.0, 1.0, 0.0])
        )
        truth = 0.4
        probe = self.cone((0.3, 0.3, 0.0), truth)
        lower, upper = M.branch_and_bound(
            *self.seeds_for(corners, probe), probe,
            tol=1.0, max_nodes=20000, rel_tol=0.0,
        )
        self.assertGreaterEqual(upper, truth)
        self.assertGreater(upper, lower, "a pruned search cannot claim a closed bracket")

    def test_a_converged_bracket_finds_the_interior_maximum(self):
        corners = (
            np.array([0.0, 0.0, 0.0]), np.array([1.0, 0.0, 0.0]), np.array([0.0, 1.0, 0.0])
        )
        truth = 0.4
        probe = self.cone((0.3, 0.3, 0.0), truth)
        lower, upper = M.branch_and_bound(
            *self.seeds_for(corners, probe), probe,
            tol=1e-3, max_nodes=200000, rel_tol=0.0,
        )
        self.assertAlmostEqual(lower, truth, places=2)
        self.assertLessEqual(upper - lower, 0.05)


class ConvexBoundTests(unittest.TestCase):
    """The acceptance bound ADR 0036 §6 adds, and the two properties everything downstream needs.

    SOUND: it never claims a patch is closer to the target surface than it is, so a certificate can
    never be bought with it. TIGHTER: it is never LOOSER than the covering-radius bound on the same
    inputs, because the caller takes the minimum of the two — which is what makes it a wall-time
    change and not a corpus change.
    """

    @staticmethod
    def brute_force_max(corners, dst_p0, dst_p1, dst_p2, samples=60):
        """max over the patch of the true distance to the destination surface, densely sampled.

        A LOWER bound on the truth (a finite sample can only miss the maximum), which is exactly the
        direction that makes it useful here: anything the bound returns must be at least this.
        """
        weights = []
        for i in range(samples + 1):
            for j in range(samples + 1 - i):
                weights.append((i / samples, j / samples))
        weights = np.array(weights)
        bary = np.stack([1.0 - weights[:, 0] - weights[:, 1], weights[:, 0], weights[:, 1]], axis=1)
        points = bary @ np.asarray(corners)
        best = np.full(len(points), np.inf)
        for t in range(len(dst_p0)):
            best = np.minimum(best, M.point_triangle_distances(
                points,
                np.tile(dst_p0[t], (len(points), 1)),
                np.tile(dst_p1[t], (len(points), 1)),
                np.tile(dst_p2[t], (len(points), 1)),
            ))
        return float(best.max())

    class FakeSurface:
        def __init__(self, triangles):
            triangles = np.asarray(triangles, dtype=np.float64)
            self.p0, self.p1, self.p2 = triangles[:, 0], triangles[:, 1], triangles[:, 2]

    def nearest(self, dst, point):
        """(distance, triangle index) — the BVH's answer, computed by exhaustion here."""
        point = np.asarray(point, dtype=np.float64)[None, :]
        distances = [
            float(M.point_triangle_distances(point, dst.p0[t:t + 1], dst.p1[t:t + 1],
                                             dst.p2[t:t + 1])[0])
            for t in range(len(dst.p0))
        ]
        index = int(np.argmin(distances))
        return distances[index], index

    def test_the_point_triangle_distance_is_exact(self):
        """Against a dense barycentric sweep of the triangle, over random configurations.

        The sweep can only OVER-report (it samples), so `computed <= sampled` everywhere is the
        soundness half and closeness is the tightness half.
        """
        rng = np.random.default_rng(20260812)
        count = 500
        a, b, c = (rng.normal(size=(count, 3)) for _ in range(3))
        points = rng.normal(size=(count, 3)) * 2.0
        computed = M.point_triangle_distances(points, a, b, c)
        step = 0.02
        grid = np.array([
            (i * step, j * step)
            for i in range(int(1 / step) + 1)
            for j in range(int(1 / step) + 1 - i)
        ])
        bary = np.stack([1.0 - grid[:, 0] - grid[:, 1], grid[:, 0], grid[:, 1]], axis=1)
        sampled = np.full(count, np.inf)
        for row in bary:
            candidate = row[0] * a + row[1] * b + row[2] * c
            sampled = np.minimum(sampled, np.linalg.norm(candidate - points, axis=1))
        self.assertTrue(np.all(computed <= sampled + 1e-12), "it under-reports nothing")
        self.assertLess(float((sampled - computed).max()), 0.02, "and it is the real minimum")

    def test_a_degenerate_triangle_never_under_reports(self):
        """A needle and a point-triangle: the barycentric denominators go to zero here.

        The fail-closed rule is what makes this safe — a non-finite result becomes infinity, so the
        convex bound is discarded and the covering-radius subdivision decides the patch.
        """
        points = np.array([[0.0, 0.0, 1.0], [5.0, 5.0, 5.0]])
        needle_a = np.array([[0.0, 0.0, 0.0], [0.0, 0.0, 0.0]])
        needle_b = np.array([[1.0, 0.0, 0.0], [0.0, 0.0, 0.0]])
        needle_c = np.array([[1.0, 1e-18, 0.0], [0.0, 0.0, 0.0]])
        got = M.point_triangle_distances(points, needle_a, needle_b, needle_c)
        self.assertTrue(np.all(np.isfinite(got) | np.isinf(got)))
        self.assertGreaterEqual(float(got[0]), 1.0 - 1e-9)
        self.assertGreaterEqual(float(got[1]), float(np.sqrt(75.0)) - 1e-9)

    def test_the_bound_holds_over_the_whole_patch(self):
        """Random patches against a random two-triangle surface: the bound is never under the truth."""
        rng = np.random.default_rng(7)
        for _ in range(200):
            dst = self.FakeSurface(rng.normal(size=(3, 3, 3)))
            corners = rng.normal(size=(3, 3)) + np.array([0.0, 0.0, 2.0])
            hits = [self.nearest(dst, corner) for corner in corners]
            bound = float(M.convex_patch_bounds(
                corners[None, :, :], np.array([[h[1] for h in hits]]), dst
            )[0])
            truth = self.brute_force_max(corners, dst.p0, dst.p1, dst.p2, samples=24)
            self.assertGreaterEqual(
                bound, truth - 1e-9,
                "the convex bound must never be below a distance the surface actually attains",
            )

    def test_the_convex_bound_never_certifies_looser_than_the_subdivision_bound(self):
        """THE MUTANT THE BRIEF ASKS FOR, and it is a property of the combination rather than luck.

        `patch_bounds` returns `min(covering, convex)`, so the answer is at most the covering-radius
        bound on identical inputs — the bound the shipped corpus was cut with. A convex bound that
        came out LARGER cannot loosen anything; one that comes out smaller only saves nodes.
        """
        rng = np.random.default_rng(99)
        for _ in range(200):
            dst = self.FakeSurface(rng.normal(size=(2, 3, 3)))
            corners = rng.normal(size=(1, 3, 3))
            hits = np.array([[self.nearest(dst, corner)[1] for corner in corners[0]]])
            distances = np.array([[self.nearest(dst, corner)[0] for corner in corners[0]]])
            covering = float(M.covering_patch_bounds(corners, distances)[0])
            combined = float(M.patch_bounds(corners, distances, hits, dst, ceiling=-1.0)[0])
            self.assertLessEqual(combined, covering + 1e-12)

    def certify_both_ways(self, dst, triangles, tol=1e-4, max_nodes=250, rel_tol=0.0):
        """The CERTIFY path — `branch_and_bound` — run with each bound over identical inputs.

        Same seeds, same probe, same stopping rule; only `bound_of` differs. That is the whole of
        what the fix changed, so it is the whole of what these compare.
        """
        cache = {}

        def probe(key, point):
            if key not in cache:
                cache[key] = self.nearest(dst, point)
            return cache[key]

        corners = np.asarray(triangles, dtype=np.float64)
        answers = [[probe(("v", index, j), corners[index][j]) for j in range(3)]
                   for index in range(len(corners))]
        distances = np.array([[a[0] for a in row] for row in answers])
        tags = np.array([[a[1] for a in row] for row in answers])
        subdivision = M.branch_and_bound(
            corners, distances, tags, probe, tol, max_nodes, rel_tol,
        )
        convex = M.branch_and_bound(
            corners, distances, tags, probe, tol, max_nodes, rel_tol,
            bound_of=lambda c, d, t, ceiling: M.patch_bounds(c, d, t, dst, ceiling),
        )
        return subdivision, convex

    def test_the_certified_bound_never_loosens_when_the_convex_bound_is_added(self):
        """MUTANT, on the CERTIFY path: the fix may only move a certificate DOWN.

        ADR 0036 §6's bound went into acceptance first and certification second, and the second half
        is the one that touches shipped numbers — every recorded `dev_source_mm_upper` and every
        switch distance derived from it. So the property is asserted where it matters: over identical
        seeds and an identical stopping rule, the convex-bounded bracket's UPPER end is never above
        the subdivision-only one's.

        THE LOWER END MAY MOVE DOWN, and that is the tightening working rather than a regression. It
        is the largest point SAMPLED, so a bracket that closes in fewer nodes has sampled fewer
        points and carries a weaker witness. The guarantee the corpus rests on is the upper end, and
        a witness is sound at any density; what is asserted here is that the pair is still a
        bracket.
        """
        rng = np.random.default_rng(4242)
        for _ in range(25):
            dst = self.FakeSurface(rng.normal(size=(3, 3, 3)))
            triangles = rng.normal(size=(2, 3, 3)) + np.array([0.0, 0.0, 1.5])
            (_lo_a, up_a), (lo_b, up_b) = self.certify_both_ways(dst, triangles)
            self.assertLessEqual(
                up_b, up_a + 1e-12,
                "the convex bound certified LOOSER than the subdivision it is minimised against",
            )
            self.assertLessEqual(lo_b, up_b + 1e-12, "a lower end above its own upper end")

    def test_a_starved_certification_is_still_above_every_attained_distance(self):
        """MUTANT, at certification tolerance: a tighter bound must still BE a bound.

        Deliberately node-starved, because that is the mode the shipped corpus meets — the certify
        bracket is capped at 1.5 M nodes and a large mesh spends it. A starved bracket must be wide
        and honest, never narrow and wrong, and the tightening must not have cost that.
        """
        rng = np.random.default_rng(31337)
        for _ in range(25):
            dst = self.FakeSurface(rng.normal(size=(3, 3, 3)))
            triangles = rng.normal(size=(2, 3, 3)) + np.array([0.0, 0.0, 1.5])
            _subdivision, (_lower, upper) = self.certify_both_ways(
                dst, triangles, tol=1e-6, max_nodes=8,
            )
            attained = max(
                self.brute_force_max(patch, dst.p0, dst.p1, dst.p2, samples=20)
                for patch in triangles
            )
            self.assertGreaterEqual(
                upper, attained - 1e-9,
                "a certified upper bound below a distance the surface actually attains is not a "
                "bound at all — this is the exact defect that survived before the loop was made "
                "testable without a BVH",
            )

    def test_a_coplanar_patch_is_proven_with_no_subdivision(self):
        """The mechanism the ADR bought: on a flat region the bound collapses to the corner maximum.

        The covering-radius bound cannot do this — it adds a whole covering radius to every corner
        distance, so proving a maximum under `e` forces every patch below `e`'s length scale. That
        is the target^-2 acceptance cost the rebuild exists to attack.
        """
        dst = self.FakeSurface([
            [[-10.0, -10.0, 0.0], [10.0, -10.0, 0.0], [10.0, 10.0, 0.0]],
            [[-10.0, -10.0, 0.0], [10.0, 10.0, 0.0], [-10.0, 10.0, 0.0]],
        ])
        # Wholly inside the first triangle (the half-plane y <= x), so all three corners see the
        # same plane — which is the case the bound exists for.
        corners = np.array([[[5.0, 0.0, 0.1], [7.0, 0.0, 0.1], [6.0, -2.0, 0.1]]])
        hits = np.array([[self.nearest(dst, corner)[1] for corner in corners[0]]])
        distances = np.array([[self.nearest(dst, corner)[0] for corner in corners[0]]])
        covering = float(M.covering_patch_bounds(corners, distances)[0])
        convex = float(M.convex_patch_bounds(corners, hits, dst)[0])
        self.assertAlmostEqual(convex, 0.1, places=9)
        self.assertGreater(covering, 2.0, "the covering radius bound is dominated by the patch size")


class ExceptionalProbeTests(unittest.TestCase):
    """A BVH that cannot answer must never tighten anything. Fail-closed, in every consumer.

    THE DEFECT THIS PINS, found by review: `bvh_probe` mapped a no-hit to `(0.0, -1)` and passed a
    NaN hit distance straight through. Zero is the most TIGHTENING value a distance can take — it
    pulls the covering bound down, it can become the `best` a bracket closes against, and it makes
    a patch look proven. NaN is worse, because `NaN > target` is False and the acceptance check
    reads that as "inside the rung".

    Both now become `UNKNOWN_DISTANCE`, which every consumer already handles by construction: the
    bound's `min_k` ignores it (each corner bounds the whole patch on its own, so one usable corner
    is enough), the live heap can never close on it, and it is not a sample so it never reaches a
    lower bound.
    """

    #: A plane at z = 0, and a SMALL patch one metre above it. The true maximum distance over that
    #: patch is 1.0, and the patch is small so that a corner answering ZERO drags the covering bound
    #: to nearly nothing — which is exactly how a tightening sentinel becomes an unsound bound.
    FLAT = [
        [[-5.0, -5.0, 0.0], [5.0, -5.0, 0.0], [5.0, 5.0, 0.0]],
        [[-5.0, -5.0, 0.0], [5.0, 5.0, 0.0], [-5.0, 5.0, 0.0]],
    ]
    PATCH = np.array([[[0.0, 0.0, 1.0], [1.0e-3, 0.0, 1.0], [0.0, 1.0e-3, 1.0]]])
    TRUTH = 1.0

    def bracket_under(self, answer):
        """`branch_and_bound` over `PATCH` against a probe that can only ever answer `answer`.

        That is the fully-failed query — an empty destination tree, or one poisoned by a non-finite
        coordinate — which is the reachable shape of this defect and the sharpest form of it.
        """
        dst = ConvexBoundTests.FakeSurface(self.FLAT)
        distances = np.full((1, 3), answer[0], dtype=np.float64)
        tags = np.full((1, 3), answer[1], dtype=np.int64)
        return M.branch_and_bound(
            self.PATCH, distances, tags, lambda _k, _p: answer,
            tol=1e-6, max_nodes=200, rel_tol=0.0,
            bound_of=lambda c, d, t, ceiling: M.patch_bounds(c, d, t, dst, ceiling),
        )

    def test_the_zero_a_failed_query_used_to_answer_certifies_a_false_bound(self):
        """THE DEFECT, executed. `(0.0, -1)` is what `bvh_probe` returned for a no-hit.

        Every corner answers zero, so the covering bound is the patch's own span — a millimetre —
        and the bracket closes there. The surface is a METRE away. This is not a loose bound, it is
        a wrong one, and nothing downstream could have known.
        """
        _lower, upper = self.bracket_under((0.0, -1))
        self.assertLess(
            upper, self.TRUTH,
            "this test exists to demonstrate an UNSOUND bound; if it no longer is one, the "
            "demonstration has rotted and the guard below is testing nothing",
        )

    def test_an_unknown_distance_keeps_the_bracket_open_instead(self):
        """MUTANT. The same query, answered honestly: nothing tightens, so nothing closes."""
        for answer in ((M.UNKNOWN_DISTANCE, -1), (float("nan"), -1)):
            with self.subTest(answer=answer[0]):
                # A NaN reaches the bound as a NaN only if the probe wrapper let it through; the
                # wrapper maps it to UNKNOWN_DISTANCE, and this pins the wrapper's law.
                mapped = (M.UNKNOWN_DISTANCE, -1) if not math.isfinite(answer[0]) else answer
                lower, upper = self.bracket_under(mapped)
                self.assertGreaterEqual(
                    upper, self.TRUTH,
                    "an unanswerable query produced an upper bound below a distance the surface "
                    "actually attains — the failure is open, not closed",
                )
                self.assertTrue(
                    math.isfinite(lower),
                    "a non-sample became a sampled lower bound, so an unmeasured deviation would "
                    "be reported as an observed one",
                )

    def test_a_dead_query_stops_instead_of_spending_the_whole_budget(self):
        """Fail-closed must not mean fail-expensively.

        Nothing answers, so no subdivision can ever produce a finite bound — and without a stop the
        loop would run the full certify budget (1.5 M nodes) pushing four infinite children per
        node, which is an unbounded heap on a defective input. The upper bound it hands back is the
        same infinity either way; only the price differs.
        """
        dst = ConvexBoundTests.FakeSurface(self.FLAT)
        distances = np.full((1, 3), M.UNKNOWN_DISTANCE, dtype=np.float64)
        tags = np.full((1, 3), -1, dtype=np.int64)
        probes = []

        def probe(_k, _p):
            probes.append(1)
            return (M.UNKNOWN_DISTANCE, -1)

        _lower, upper = M.branch_and_bound(
            self.PATCH, distances, tags, probe, tol=1e-9, max_nodes=1_500_000, rel_tol=0.0,
            bound_of=lambda c, d, t, ceiling: M.patch_bounds(c, d, t, dst, ceiling),
        )
        self.assertFalse(math.isfinite(upper), "the bracket must stay open")
        self.assertLess(len(probes), 16, f"it spent {len(probes)} probes proving nothing")

    def test_a_measured_corner_still_bounds_a_patch_whose_neighbour_is_unknown(self):
        """FAIL-CLOSED IS NOT FAIL-USELESS: one usable corner is enough, and that is why.

        The covering bound holds for EACH corner independently, so `min_k` skipping an unknown one
        is a tightening the geometry permits rather than a hole. Subdivision therefore recovers: the
        midpoints get real answers and the patch decides. Without this the fix would trade a wrong
        bound for a lane that refuses everything near a defect.
        """
        dst = ConvexBoundTests.FakeSurface(self.FLAT)
        honest = ConvexBoundTests().nearest
        distances = np.array([[M.UNKNOWN_DISTANCE,
                               honest(dst, self.PATCH[0][1])[0],
                               honest(dst, self.PATCH[0][2])[0]]])
        tags = np.array([[-1, honest(dst, self.PATCH[0][1])[1], honest(dst, self.PATCH[0][2])[1]]])
        bounds = M.patch_bounds(self.PATCH, distances, tags, dst, self.TRUTH)
        self.assertTrue(np.isfinite(bounds[0]), "one measured corner bounds the whole patch")
        self.assertGreaterEqual(float(bounds[0]), self.TRUTH - 1e-9)

    def test_an_unknown_is_never_a_witness(self):
        """The lower end is a WITNESS, and an unanswered query is not one.

        Folding `UNKNOWN_DISTANCE` into `best` would report an infinite deviation as if the surface
        had been observed to attain it — and would let the stopping rule close instantly on
        `inf <= inf + slack` and return that as a measurement.
        """
        self.assertEqual(M.sampled_max(0.5, M.UNKNOWN_DISTANCE), 0.5)
        self.assertEqual(M.sampled_max(0.5, float("nan")), 0.5)
        self.assertEqual(M.sampled_max(0.5, 0.9, M.UNKNOWN_DISTANCE), 0.9)

if __name__ == "__main__":
    unittest.main(verbosity=2)
