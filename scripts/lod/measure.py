"""How far a far shape lies from the near one, and whether its surface is sound — taken on decoded
GLB bytes, never on a Blender datablock.

A number taken off the mesh that went INTO the exporter certifies the exporter's input, not the
asset: float32 quantisation, vertex splitting, index re-ordering and axis conversion all happen
after it. So both surfaces arrive as decoded bytes.

WHY THE WORST CASE IS PROVEN AND NOT SAMPLED. `certified_deviation` is a branch-and-bound over
sub-triangles that exploits d(p) = distance(p, other surface) being 1-Lipschitz: over a patch S with
corners v0,v1,v2,

    max_{p in S} d(p) <= min_k ( d(v_k) + max_j |v_k - v_j| )

— the covering-radius bound. The queue expands the largest upper bound first and stops when the best
bound is within tolerance of the best sample seen, which BRACKETS the true worst case. The UPPER end
is the answer, so a bracket that failed to close switches a shape later and never too early.
Sampling, at any density anyone can afford, proves nothing about the spike that pops.

THE SECOND BOUND MAKES THIS AFFORDABLE. The covering radius shows a maximum is under `e` only by
cutting every patch on the whole surface below `e`'s length scale, whether or not the two surfaces
are anywhere near each other there. But distance to a FIXED triangle is convex, so over a patch its
maximum sits at a corner, and the BVH already returns WHICH triangle it hit:

    max_{p in S} d(p) <= min_k max_j dist(v_j, tri_k)

Nine point-triangle distances, no query, no subdivision — and on a near-coplanar region it collapses
to the largest corner distance and proves the patch outright. `patch_bounds` takes the minimum of
the two, so it can only tighten.
"""

import heapq
import json
import math
import struct

import numpy as np

# glTF componentType enum -> numpy dtype. Covers indices and vertex attributes alike.
_COMPONENT = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16,
              5125: np.uint32, 5126: np.float32}
_NCOMP = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class Refusal(Exception):
    """A named, loud refusal: the asset is outside what this pipeline certifies."""

    def __init__(self, reason, detail):
        super().__init__(f"{reason}: {detail}")
        self.reason = reason
        self.detail = detail


# ── the resolution of the measure ────────────────────────────────────────────────────────────────

#: When the bracket on a deviation is closed: within this many metres, or this fraction of the
#: deviation, whichever is larger. The upper end is what ships, so a wider bracket switches a shape
#: later. The fraction is what makes the proof affordable: closing a bracket to a fixed width costs
#: more the smaller the answer.
DEVIATION_TOL_M = 2.0e-5
DEVIATION_REL_TOL = 0.01

#: Patches one direction may expand before it hands back the bracket it has. A count and never a
#: clock: the answer has to be the same on every machine.
DEVIATION_MAX_NODES = 1_500_000

#: A triangle is degenerate when its area is at or under the square of this fraction of the mesh's
#: diagonal: both its extents then lie at one point's scale, and it has no direction to face. Below
#: that a needle still passes, for it has a real area.
DEGENERATE_FRACTION = 1.0e-5


# ── decoding the shipped bytes ───────────────────────────────────────────────────────────────────

def glb_chunks_from_bytes(blob, path="<bytes>"):
    """The JSON dict and the BIN blob of a glb. Stdlib + a struct unpack, no importer involved."""
    magic, _version, length = struct.unpack_from("<4sII", blob, 0)
    if magic != b"glTF":
        raise Refusal("not-a-glb", path)
    offset, gltf, binary = 12, None, None
    while offset < min(length, len(blob)):
        chunk_length, chunk_type = struct.unpack_from("<II", blob, offset)
        payload = blob[offset + 8: offset + 8 + chunk_length]
        if chunk_type == 0x4E4F534A:
            gltf = json.loads(payload)
        elif chunk_type == 0x004E4942:
            binary = payload
        offset += 8 + chunk_length + (-chunk_length % 4)
    if gltf is None:
        raise Refusal("no-json-chunk", path)
    return gltf, binary


def _accessor(gltf, binary, index):
    """One accessor as an (count, ncomp) array, honouring byteStride. Sparse accessors refused."""
    accessor = gltf["accessors"][index]
    if "sparse" in accessor:
        raise Refusal("sparse-accessor", f"accessor {index}")
    ncomp = _NCOMP[accessor["type"]]
    dtype = _COMPONENT[accessor["componentType"]]
    count = accessor["count"]
    if "bufferView" not in accessor:
        return np.zeros((count, ncomp), dtype=dtype)
    view = gltf["bufferViews"][accessor["bufferView"]]
    base = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    stride = view.get("byteStride") or np.dtype(dtype).itemsize * ncomp
    raw = np.frombuffer(binary, dtype=np.uint8, count=stride * count, offset=base)
    raw = raw.reshape(count, stride)[:, : np.dtype(dtype).itemsize * ncomp]
    return np.ascontiguousarray(raw).view(dtype).reshape(count, ncomp)


#: glTF is Y-up and right-handed; Blender is Z-up. The exporter rotates -90 deg about X on the way
#: out, so a shipped position (x, y, z) is the Blender position (x, -z, y). Deviation is
#: rotation-invariant, but the source surface lives in Blender coordinates and the two must be
#: compared in ONE frame — measuring across the conversion would silently compare a mesh with a
#: rotated copy of itself and report a hull-sized "deviation".
def gltf_to_blender(points):
    out = np.empty_like(points)
    out[:, 0] = points[:, 0]
    out[:, 1] = -points[:, 2]
    out[:, 2] = points[:, 1]
    return out


def primitive_of(gltf):
    """The one primitive a shipped far shape must be. Refuses anything else."""
    meshes = gltf.get("meshes", [])
    if len(meshes) != 1:
        raise Refusal("multi-mesh-glb", f"{len(meshes)} meshes; a far shape holds exactly 1")
    mesh = meshes[0]
    primitives = mesh["primitives"]
    if len(primitives) != 1:
        raise Refusal(
            "multi-primitive-mesh",
            f"mesh {mesh.get('name')!r} splits into {len(primitives)} primitives; the loader "
            f"reads primitive 0 only, so the rest would never be drawn",
        )
    return primitives[0]


def from_glb(path, name=None):
    """A `Surface` built from the bytes on disk."""
    name = name or path
    with open(path, "rb") as handle:
        gltf, binary = glb_chunks_from_bytes(handle.read(), name)
    primitive = primitive_of(gltf)
    attributes = primitive["attributes"]
    if primitive.get("mode", 4) != 4:
        raise Refusal("not-triangles", f"{name} primitive mode {primitive.get('mode')}")
    if "indices" not in primitive:
        raise Refusal("non-indexed-primitive", name)
    for required in ("POSITION", "NORMAL", "TEXCOORD_0"):
        if required not in attributes:
            raise Refusal("missing-attribute", f"{name} has no {required}")
    for banned, reason in (("JOINTS_0", "skinned-mesh"), ("WEIGHTS_0", "skinned-mesh")):
        if banned in attributes:
            raise Refusal(reason, f"{name} carries {banned}")
    if primitive.get("targets"):
        raise Refusal("morph-mesh", f"{name} carries {len(primitive['targets'])} morph targets")

    indices = _accessor(gltf, binary, primitive["indices"]).astype(np.int64).reshape(-1, 3)
    positions = gltf_to_blender(_accessor(gltf, binary, attributes["POSITION"]).astype(np.float64))
    normals = gltf_to_blender(_accessor(gltf, binary, attributes["NORMAL"]).astype(np.float64))
    uvs = _accessor(gltf, binary, attributes["TEXCOORD_0"]).astype(np.float64)
    return Surface(positions, indices, normals[indices], uvs[indices], name)


# ── the surface ──────────────────────────────────────────────────────────────────────────────────

class Surface:
    """Positions, triangles, per-corner normals and UVs, and what is derived from them."""

    def __init__(self, verts, tri_v, corner_n, corner_uv, name):
        self.name = name
        self.verts = np.ascontiguousarray(verts, dtype=np.float64)
        self.tri_v = np.ascontiguousarray(tri_v, dtype=np.int64)
        self.corner_n = np.ascontiguousarray(corner_n, dtype=np.float64)
        self.corner_uv = np.ascontiguousarray(corner_uv, dtype=np.float64)

        self.p0 = self.verts[self.tri_v[:, 0]]
        self.p1 = self.verts[self.tri_v[:, 1]]
        self.p2 = self.verts[self.tri_v[:, 2]]
        cross = np.cross(self.p1 - self.p0, self.p2 - self.p0)
        self.tri_area = 0.5 * np.linalg.norm(cross, axis=1)
        self.tri_count = int(len(self.tri_v))
        self.vert_count = int(len(self.verts))

        self.diagonal = float(np.linalg.norm(self.verts.max(axis=0) - self.verts.min(axis=0)))
        #: Farthest vertex from the object's ORIGIN, never from the box's centre: the game measures
        #: a switch distance to the origin, and the surface may be this much nearer.
        self.origin_radius = (
            float(np.linalg.norm(self.verts, axis=1).max()) if len(self.verts) else 0.0
        )
        self._bvh = None

    # -- geometry helpers ------------------------------------------------------------------------
    @property
    def bvh(self):
        if self._bvh is None:
            from mathutils.bvhtree import BVHTree

            self._bvh = BVHTree.FromPolygons(
                [tuple(v) for v in self.verts],
                [tuple(int(i) for i in t) for t in self.tri_v],
                all_triangles=True,
            )
        return self._bvh

    def digest(self):
        """A stable hash of everything that ships: what makes two primitives one geometry.

        Positions, per-corner normals and UVs at full precision, and each triangle's corner ORDER,
        so meshes that differ in one bit of an attribute or in a winding stay apart. What stays out
        is a serializer's own choice: which corner is listed first (each triangle is rotated to
        start at its lowest vertex index, which keeps the winding) and the order of the triangles.
        """
        import hashlib

        # Rotate each triangle to start at its smallest index: winding-preserving, listing-agnostic.
        starts = np.argmin(self.tri_v, axis=1)
        columns = (starts[:, None] + np.arange(3)[None, :]) % 3
        rows = np.take_along_axis(self.tri_v, columns, axis=1)
        normals = np.take_along_axis(
            self.corner_n, columns[:, :, None].repeat(3, axis=2), axis=1
        )
        uvs = np.take_along_axis(self.corner_uv, columns[:, :, None].repeat(2, axis=2), axis=1)

        # Sort by the triangle rows only; the attributes ride along so equal geometry with
        # different attributes still separates.
        order = np.lexsort(rows.T[::-1])
        h = hashlib.sha256()
        h.update(np.ascontiguousarray(self.verts).tobytes())
        h.update(np.ascontiguousarray(rows[order]).tobytes())
        h.update(np.ascontiguousarray(normals[order]).tobytes())
        h.update(np.ascontiguousarray(uvs[order]).tobytes())
        return h.hexdigest()

    def welded(self, tol=1e-9):
        """Vertex indices remapped so coincident positions share one index (glTF splits corners).

        Non-finite coordinates are folded to zero for the weld only. They are a defect in their own
        right and `faults` counts them; letting a NaN through to the integer cast here would raise
        a warning and make the topology counters meaningless on top of the real failure.
        """
        clean = np.nan_to_num(self.verts, nan=0.0, posinf=0.0, neginf=0.0)
        keys = np.round(clean / tol).astype(np.int64)
        _, inverse = np.unique(keys, axis=0, return_inverse=True)
        return inverse.reshape(-1)

    # -- soundness -------------------------------------------------------------------------------
    def faults(self):
        """What a distance cannot see, as sentences; empty for a sound surface."""
        if not self.tri_count:
            return ["no triangles at all"]
        weld = self.welded()
        faces = np.sort(weld[self.tri_v], axis=1)
        _, counts = np.unique(faces, axis=0, return_counts=True)
        duplicates = int((counts - 1).sum())

        nonfinite = int(
            (~np.isfinite(self.verts)).sum()
            + (~np.isfinite(self.corner_n)).sum()
            + (~np.isfinite(self.corner_uv)).sum()
        )

        # Every edge shared by exactly two faces must be traversed once in each direction. A flipped
        # winding shows as the same directed edge appearing twice.
        directed = np.concatenate([
            np.stack([weld[self.tri_v[:, 0]], weld[self.tri_v[:, 1]]], axis=1),
            np.stack([weld[self.tri_v[:, 1]], weld[self.tri_v[:, 2]]], axis=1),
            np.stack([weld[self.tri_v[:, 2]], weld[self.tri_v[:, 0]]], axis=1),
        ])
        _, inverse, edge_counts = np.unique(
            np.sort(directed, axis=1), axis=0, return_inverse=True, return_counts=True
        )
        inverse = inverse.reshape(-1)
        interior = edge_counts[inverse] == 2
        forward = directed[:, 0] < directed[:, 1]
        order = np.argsort(inverse[interior], kind="stable")
        pairs = forward[interior][order].reshape(-1, 2)
        flips = int((pairs[:, 0] == pairs[:, 1]).sum())

        # Consistent winding says nothing of which side is out; a closed part's volume does. Part by
        # part, for a large sound one would outweigh the small one that is wrong.
        balance = np.bincount(inverse, weights=np.where(forward, 1.0, -1.0))
        face = np.tile(np.arange(self.tri_count), 3)
        part = np.arange(self.tri_count)
        while True:
            lowest = np.full(len(edge_counts), self.tri_count)
            np.minimum.at(lowest, inverse, part[face])
            joined = lowest[inverse].reshape(3, -1).min(axis=0)
            if (joined == part).all():
                break
            part = joined
        volume = np.bincount(
            part, weights=np.einsum("ij,ij->i", self.p0, np.cross(self.p1, self.p2)) / 6.0,
            minlength=self.tri_count,
        )
        volume[part[face[balance[inverse] != 0]]] = 0.0
        inside_out = int((volume < -(DEGENERATE_FRACTION * self.diagonal) ** 3).sum())

        flat = int((self.tri_area <= (DEGENERATE_FRACTION * self.diagonal) ** 2).sum())
        return [f"{count} {what}" for count, what in (
            (duplicates, "duplicate face(s)"),
            (nonfinite, "non-finite attribute component(s)"),
            (flips, "edge(s) both of whose faces run the same way: one of them faces inward"),
            (inside_out, "closed part(s) inside out: a mirrored shape needs its faces turned too"),
            (flat, "triangle(s) without area"),
        ) if count]


# ── the patch bounds ─────────────────────────────────────────────────────────────────────────────

def point_triangle_distances(points, a, b, c):
    """Distance from each of `points` to the triangle (a, b, c), elementwise. Shapes (N, 3).

    Ericson's region test, written branchlessly so a whole seed pass is one numpy call. The regions
    are applied in REVERSE priority order (interior, BC, AC, C, AB, B, A) because the reference
    algorithm returns from the first region that matches, and a later `where` would otherwise
    overwrite an earlier decision.

    SOUNDNESS DOES NOT DEPEND ON THE REGION LOGIC BEING RIGHT, only on the point being ON the
    triangle. Every branch returns |p - q| for some q in the convex hull of a, b, c, so the answer
    is never BELOW the true point-triangle distance — and `convex_patch_bounds` only ever needs an
    upper bound. A region bug would cost tightness, never a false certificate. `test_refusals`
    pins the tightness against a brute-force reference anyway.

    IT FAILS CLOSED. A needle triangle can drive the barycentric denominators to zero and produce a
    non-finite closest point, which would be an UNDER-report — the one direction that is not safe.
    Any non-finite answer becomes infinity, so the caller's `min` discards the convex bound and the
    covering-radius subdivision decides the patch.
    """
    ab, ac = b - a, c - a
    ap = points - a
    d1 = (ab * ap).sum(-1)
    d2 = (ac * ap).sum(-1)
    bp = points - b
    d3 = (ab * bp).sum(-1)
    d4 = (ac * bp).sum(-1)
    cp = points - c
    d5 = (ab * cp).sum(-1)
    d6 = (ac * cp).sum(-1)
    va = d3 * d6 - d5 * d4
    vb = d5 * d2 - d1 * d6
    vc = d1 * d4 - d3 * d2

    def _ratio(numerator, denominator):
        safe = np.where(denominator == 0.0, 1.0, denominator)
        return np.clip(numerator / safe, 0.0, 1.0)

    # Interior of the face.
    denominator = va + vb + vc
    v = _ratio(vb, denominator)
    w = _ratio(vc, denominator)
    closest = a + v[..., None] * ab + w[..., None] * ac
    # Edge BC, then AC, then C, then AB, then B, then A — increasing priority.
    mask = (va <= 0) & ((d4 - d3) >= 0) & ((d5 - d6) >= 0)
    t = _ratio(d4 - d3, (d4 - d3) + (d5 - d6))
    closest = np.where(mask[..., None], b + t[..., None] * (c - b), closest)
    mask = (vb <= 0) & (d2 >= 0) & (d6 <= 0)
    t = _ratio(d2, d2 - d6)
    closest = np.where(mask[..., None], a + t[..., None] * ac, closest)
    mask = (d6 >= 0) & (d5 <= d6)
    closest = np.where(mask[..., None], c, closest)
    mask = (vc <= 0) & (d1 >= 0) & (d3 <= 0)
    t = _ratio(d1, d1 - d3)
    closest = np.where(mask[..., None], a + t[..., None] * ab, closest)
    mask = (d3 >= 0) & (d4 <= d3)
    closest = np.where(mask[..., None], b, closest)
    mask = (d1 <= 0) & (d2 <= 0)
    closest = np.where(mask[..., None], a, closest)
    out = np.linalg.norm(points - closest, axis=-1)
    return np.where(np.isfinite(out), out, np.inf)


def covering_patch_bounds(corners, distances):
    """The covering-radius bound over N patches at once: min_k ( d(v_k) + max_j |v_k - v_j| ).

    Valid because d is 1-Lipschitz and |p - v_k| is convex, so its maximum over the triangle is
    attained at another CORNER — a triangle being the convex hull of its three vertices. Batched
    because it is priced four children at a time inside the loop and a whole surface at a time at
    the seeds.
    """
    spans = np.linalg.norm(corners[:, :, None, :] - corners[:, None, :, :], axis=-1)
    return (distances + spans.max(axis=2)).min(axis=1)


def convex_patch_bounds(corners, hits, dst):
    """THE CONVEX BOUND: min_k max_j dist(v_j, tri_k), over N patches at once.

    `hits[n][k]` is the index of the triangle of `dst` that the BVH returned as NEAREST to corner k
    of patch n, or -1 when the query hit nothing.

    WHY IT IS AN UPPER BOUND. For a FIXED triangle T, p -> dist(p, T) is convex, so its maximum over
    a patch — the convex hull of three corners — is attained at a corner. And dist(p, dst) <=
    dist(p, T) for every T in dst. So for each corner's nearest triangle tri_k,

        max_{p in S} dist(p, dst) <= max_{p in S} dist(p, tri_k) = max_j dist(v_j, tri_k)

    and the minimum over k of those three numbers is the tightest of three valid bounds. Nine
    point-triangle distances, no BVH query, and no subdivision.

    On a near-coplanar region all three corners see the same plane, `max_j dist(v_j, tri_k)`
    collapses to the largest corner distance, and the patch is proven without subdivision.
    """
    count = len(corners)
    best = np.full(count, np.inf)
    for k in range(3):
        index = hits[:, k]
        present = index >= 0
        safe = np.where(present, index, 0)
        a, b, c = dst.p0[safe], dst.p1[safe], dst.p2[safe]
        worst = np.zeros(count)
        for j in range(3):
            worst = np.maximum(worst, point_triangle_distances(corners[:, j], a, b, c))
        best = np.minimum(best, np.where(present, worst, np.inf))
    return best


def patch_bounds(corners, distances, hits, dst, ceiling):
    """Both bounds, minimised — and the expensive one skipped where the cheap one already closed."""
    bounds = covering_patch_bounds(corners, distances)
    open_patches = np.flatnonzero(bounds > ceiling)
    if len(open_patches):
        bounds[open_patches] = np.minimum(
            bounds[open_patches],
            convex_patch_bounds(corners[open_patches], hits[open_patches], dst),
        )
    return bounds


# ── the certified deviation ──────────────────────────────────────────────────────────────────────

def branch_and_bound(corners, distances, tags, probe, tol, max_nodes,
                     rel_tol=0.0, bound_of=None):
    """Bracket max over the seed patches of a 1-Lipschitz distance field. Returns (lower, upper).

    `probe(key, point) -> (distance, tag)` is injected rather than reached for, so the loop can be
    regression-tested against a synthetic field with a KNOWN interior maximum, without Blender and
    without a BVH. That is not a convenience: an earlier version of this function returned an "upper
    bound" that was not one, and no test could have caught it because the only way to call it was
    through a mesh whose true worst case nobody knew independently.

    THE TAG IS WHATEVER THE BOUND NEEDS, and the loop never reads it — it only carries it from the
    probe that produced a corner to the `bound_of` that consumes it. For a BVH probe it is the index
    of the nearest triangle, which is what the convex bound is computed from.

    `bound_of(corners, distances, tags, ceiling) -> bounds` prices a BATCH of patches; the default
    is the covering-radius bound alone, which needs nothing but the patch. `ceiling` is the value
    the caller is about to compare against, so a bound function may skip its expensive half where
    the cheap half has already closed.

    THE PRUNED PATCHES ARE PART OF THE ANSWER. A child whose bound is already within tolerance is
    not queued — expanding it cannot improve the lower bound enough to matter — but its bound still
    BOUNDS a region of the surface, and that region may hold a maximum above every point sampled so
    far. Dropping it on the floor and then reporting `max(best, live_heap_top)` reports a number
    that is not an upper bound at all. Every pruned bound is folded into `pruned` and into the
    returned upper endpoint, which is what makes the endpoint's name true.

    `tol`/`rel_tol` close the bracket.
    """
    if bound_of is None:
        def bound_of(patch_corners, patch_distances, _tags, _ceiling):
            return covering_patch_bounds(patch_corners, patch_distances)

    corners = np.asarray(corners, dtype=np.float64)
    distances = np.asarray(distances, dtype=np.float64)
    tags = (np.zeros(distances.shape, dtype=np.int64) if tags is None
            else np.asarray(tags, dtype=np.int64))

    # THE LOWER END IS A WITNESS AND ONLY MEASUREMENTS ARE WITNESSES. A corner the probe could not
    # answer for carries `UNKNOWN_DISTANCE`; it belongs in the bound, which the heap keeps open on
    # it, and nowhere near `best`, which the stopping rule closes against.
    finite = distances[np.isfinite(distances)]
    best = float(finite.max()) if finite.size else 0.0
    observed = bool(finite.size)
    bounds = bound_of(corners, distances, tags, best)
    heap = []
    counter = 0
    for t in range(len(corners)):
        counter += 1
        heapq.heappush(heap, (-float(bounds[t]), counter, corners[t], distances[t], tags[t]))

    pruned = 0.0
    nodes = 0
    while heap:
        live = -heap[0][0]
        slack = max(tol, rel_tol * best)
        if live <= best + slack or nodes >= max_nodes:
            break
        # A DEAD QUERY CANNOT BE SUBDIVIDED INTO A LIVE ONE. When nothing has answered yet — an
        # empty destination tree, or one built from non-finite coordinates, both of which Blender
        # reports as "no hit" at EVERY point (measured) — every child of every patch is unknown too,
        # and expanding them would spend the whole node budget growing a heap of infinities. Stop
        # and hand back the infinite upper bound the caller must refuse anyway.
        #
        # The test is "nothing has answered YET", not "this patch is unknown", because one usable
        # corner anywhere is enough for subdivision to recover: the covering bound holds for each
        # corner independently, so a live tree resolves an unknown patch at its midpoints.
        if not observed and not math.isfinite(live):
            break
        _, _, patch, patch_d, patch_t = heapq.heappop(heap)
        nodes += 1
        a, b, c = patch
        ab, bc, ca = 0.5 * (a + b), 0.5 * (b + c), 0.5 * (c + a)
        d_ab, t_ab = probe(("m", tuple(ab)), ab)
        d_bc, t_bc = probe(("m", tuple(bc)), bc)
        d_ca, t_ca = probe(("m", tuple(ca)), ca)
        best = sampled_max(best, d_ab, d_bc, d_ca)
        observed = observed or any(math.isfinite(d) for d in (d_ab, d_bc, d_ca))
        slack = max(tol, rel_tol * best)
        children = np.array([(a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)])
        child_d = np.array([
            (patch_d[0], d_ab, d_ca), (d_ab, patch_d[1], d_bc),
            (d_ca, d_bc, patch_d[2]), (d_ab, d_bc, d_ca),
        ])
        child_t = np.array([
            (patch_t[0], t_ab, t_ca), (t_ab, patch_t[1], t_bc),
            (t_ca, t_bc, patch_t[2]), (t_ab, t_bc, t_ca),
        ])
        child_bounds = bound_of(children, child_d, child_t, best + slack)
        for index in range(4):
            sub = float(child_bounds[index])
            if sub > best + slack:
                counter += 1
                heapq.heappush(heap, (
                    -sub, counter, children[index], child_d[index], child_t[index],
                ))
            else:
                pruned = max(pruned, sub)

    live = -heap[0][0] if heap else 0.0
    return best, max(best, pruned, live)


#: What a probe answers when it CANNOT answer. Infinity, never zero, and the difference is the whole
#: of this constant's reason to exist.
#:
#: A `find_nearest` that returns no hit, or a hit whose distance is NaN, is not the statement "this
#: point is on the surface" — it is "this query failed". Mapping it to 0.0 said the first, and a
#: zero is the most TIGHTENING value there is: it drives the covering bound down, and it can become
#: the `best` a bracket closes against. Infinity says the second, and every consumer already handles it correctly by construction
#: — `min_k` over the corners ignores it (each corner bounds the patch on its own, so one usable
#: corner is enough), the live heap can never close on it, and a sampled value that is not a number
#: is not a sample.
UNKNOWN_DISTANCE = math.inf


def bvh_probe(dst):
    """`(distance, nearest triangle index)` against `dst`, memoized. Blender-only (mathutils).

    FAIL-CLOSED, the same law `point_triangle_distances` follows: an answer that is not a finite
    distance becomes `UNKNOWN_DISTANCE` with no triangle, so it can only ever force subdivision or
    refusal. It can never tighten a bound and it can never be mistaken for a measurement.

    It happens two ways: a destination surface with no triangles, and a non-finite coordinate in
    either surface. `Surface.faults` names both, and a far shape is asked for them before it is
    measured; from a near surface they reach the answer as that distance.
    """
    from mathutils import Vector

    find = dst.bvh.find_nearest
    cache = {}

    def probe(key, point):
        value = cache.get(key)
        if value is None:
            hit = find(Vector(point))
            distance = hit[3] if hit[0] is not None else None
            if distance is None or not math.isfinite(distance):
                value = (UNKNOWN_DISTANCE, -1)
            else:
                value = (float(distance), int(hit[2]))
            cache[key] = value
        return value

    return probe


def sampled_max(current, *values):
    """The largest value ACTUALLY MEASURED, ignoring the ones that are not measurements.

    A lower bound is a witness — "the surface attains at least this" — and `UNKNOWN_DISTANCE` is
    the absence of a witness rather than an enormous one. Folding it in would report an infinite
    deviation as if it had been observed; dropping it leaves the lower end honest while the bound
    side, which is where the infinity belongs, keeps the bracket open.
    """
    for value in values:
        if math.isfinite(value) and value > current:
            current = value
    return current


def seed_patches(src, probe):
    """Every triangle of `src` as a seed patch: (corners, corner distances, corner tags).

    One probe per REFERENCED vertex — an unreferenced vertex is not on the surface, and a bound or a
    witness taken from one would be a statement about a point the mesh does not have.
    """
    corner_d = np.zeros(src.vert_count, dtype=np.float64)
    corner_t = np.full(src.vert_count, -1, dtype=np.int64)
    for index in np.unique(src.tri_v):
        distance, tag = probe(int(index), src.verts[index])
        corner_d[index] = distance
        corner_t[index] = tag
    corners = np.stack([src.p0, src.p1, src.p2], axis=1)
    return corners, corner_d[src.tri_v], corner_t[src.tri_v]


def _one_way(src, dst):
    """Certified max over `src`'s surface of the distance to `dst`. Returns (lower, upper) metres."""
    probe = bvh_probe(dst)
    corners, distances, tags = seed_patches(src, probe)

    def bound_of(patch_corners, patch_distances, patch_tags, ceiling):
        return patch_bounds(patch_corners, patch_distances, patch_tags, dst, ceiling)

    return branch_and_bound(corners, distances, tags, probe, DEVIATION_TOL_M, DEVIATION_MAX_NODES,
                            DEVIATION_REL_TOL, bound_of)


def bracket_mm(deviation_mm):
    """How far apart two measurements of one pair of surfaces may lie, in millimetres.

    Each is the upper end of a bracket this wide around the same truth, and where in it depends on
    the last bits of the processor's arithmetic.
    """
    return max(DEVIATION_TOL_M * 1000.0, DEVIATION_REL_TOL * deviation_mm)


def certified_deviation(a, b):
    """The proven upper bound on how far the two surfaces lie apart, in millimetres.

    BOTH WAYS, and the worse of the two: a shape that left out a boss is arbitrarily close to the
    near one measured from the far one, and only the other direction sees the missing metal.
    """
    return max(_one_way(a, b)[1], _one_way(b, a)[1]) * 1000.0
