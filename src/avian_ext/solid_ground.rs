//! Solid ground: the terrain answers a body from under its surface. Parry answers a heightfield
//! one triangle at a time and from its front only (the field's `FIX_INTERNAL_EDGES` normal cones
//! discard a contact through a triangle's back, `terrain_grid::heightfield_collider`), so a
//! triangle a body has sunk far enough under answers nothing and the body falls through.
//! [`contacts`], the fork's `ContactSource` (`OVERMATCH_PATCH.md`, "Contact source"), keeps
//! parry's contacts bit for bit and adds, for each triangle under the body that parry answered
//! with no point and that the body is buried under, the contact the solid gives: the body pushed
//! out along the triangle's normal by its depth under the triangle's plane. It declines every
//! pair without a heightfield.
//!
//! The law, in the field's frame, for a body that is a cuboid or a convex polyhedron (any other
//! shape against the terrain is a bug):
//! - The body's lower envelope is its faces whose outward normal points down; a vertical face is
//!   not one of them. A face vertical to within the rounding of the body's pose is one or not as
//!   its posed normal rounds, and when it is, its upper edge adds corners at their own depths.
//! - Its corners over a triangle T are the vertices of each lower face's plan clipped to T's closed
//!   plan, lifted back onto the face: the face's vertices over T, its edges crossing T's edges, and
//!   T's vertices under the face, lifted to a convex combination of the face's vertex heights. A
//!   hull vertex or edge is the corner of its first lower face in face order; a T vertex is the
//!   corner of the hull vertex standing on it, else of the first lower face over it with area in
//!   plan there. A corner's depth is its signed distance to T's plane, negative below it.
//! - T is buried when a corner's depth is negative. Its points are its corners whose depth is
//!   within the query's reach, each anchored at its corner and at the foot of its depth on T's
//!   plane, along T's face normal (up).
//! - A corner on an edge or a vertex that buried triangles of one plane share is one point, the
//!   lowest-id triangle's (on an edge that is the triangle `HeightGrid::height_at` gives the edge);
//!   at a crease, where the planes differ, each triangle gives its own. One plane is a fact of the
//!   samples, decided exactly (`Facet::gradient`): the triangles' rounded normals differ from cell
//!   to cell even on level ground. Samples not exactly coplanar are a crease.
//! - Triangles of one gradient share one manifold, along its lowest-id triangle's normal, the
//!   others have one each, after parry's, in triangle-id order.
//! - Every point's feature ids carry [`SUPPLEMENT`]: the terrain side is T's face, the body side its
//!   corner's feature (vertex v; edge e crossing T's edge k as 3e + k; T's vertex w under face f as
//!   N + 3f + w, N the body's vertex count). Unique in the pair in either order, so a point's warm
//!   start follows it and no other (`contact_match`).
//!
//! The depth is to T's own plane, not the solid's least way out: at a ridge each plane lies on or
//! over the surface near it, and at a valley the solver's repeated passes reach the air between the
//! two planes. A wholly buried body pairs with the field because the field's bounds reach the
//! play-area floor (`terrain_grid::heightfield_collider`).

use std::ops::ControlFlow;

use avian3d::collision::collider::contact_query::{
    convert_contact_manifolds, parry_contact_manifolds,
};
use avian3d::parry::bounding_volume::Aabb;
use avian3d::parry::math::Pose;
use avian3d::parry::query::TrackedContact;
use avian3d::parry::shape::{ConvexPolyhedron, HeightField, PackedFeatureId, Shape, Triangle};
use avian3d::prelude::{Collider, ContactManifold};
use bevy::math::{Quat, Vec3};

/// The bit every supplemented feature id sets: bit 29 of parry's 30-bit feature code, over every
/// terrain triangle id (`terrain_grid::heightfield_collider`) and hull code ([`Hull::of`]).
pub const SUPPLEMENT: u32 = 1 << 29;

type Raw = avian3d::parry::query::ContactManifold<(), ()>;

/// The fork's `ContactSource` for [`Collider`].
#[expect(
    clippy::too_many_arguments,
    reason = "the fork's `ContactSource` signature: both colliders' shapes and poses, the reach and \
              the output"
)]
pub fn contacts(
    collider1: &Collider,
    position1: Vec3,
    rotation1: Quat,
    collider2: &Collider,
    position2: Vec3,
    rotation2: Quat,
    reach: f32,
    manifolds: &mut Vec<ContactManifold>,
) -> bool {
    let (shape1, shape2) = (collider1.shape_scaled(), collider2.shape_scaled());
    let (field, body, flipped) = match (shape1.as_heightfield(), shape2.as_heightfield()) {
        (None, None) => return false,
        (Some(field), _) => (field, shape2, false),
        (None, Some(field)) => (field, shape1, true),
    };
    assert!(
        position1.is_finite()
            && position2.is_finite()
            && rotation1.is_finite()
            && rotation2.is_finite(),
        "a body meets the terrain at a non-finite pose: nothing upstream checks one, and the law \
         would read it as not buried"
    );
    let hull = Hull::of(body.0.as_ref()).unwrap_or_else(|| {
        panic!(
            "solid ground answers a cuboid or a convex polyhedron against the terrain, and a {:?} \
             meets it: give the body one of those shapes or keep it off the terrain's layers",
            body.shape_type()
        )
    });
    let mut raw = Vec::with_capacity(manifolds.len());
    parry_contact_manifolds(
        collider1, position1, rotation1, collider2, position2, rotation2, reach, &mut raw,
    )
    .expect("parry answers a heightfield against a cuboid or a convex polyhedron");
    let pose12 =
        Pose::from_parts(position1, rotation1).inv_mul(&Pose::from_parts(position2, rotation2));
    // The body in the field's frame, as parry's heightfield query poses it.
    let body_pose = if flipped { pose12.inverse() } else { pose12 };
    supplement(field, &hull, &body_pose, flipped, reach, &mut raw);
    manifolds.clear();
    convert_contact_manifolds(&raw, position1, rotation1, position2, manifolds);
    true
}

/// Appends to parry's `raw` manifolds the supplements of `hull`, posed in the field's frame by
/// `pose`. Allocates nothing unless a triangle is buried.
fn supplement(
    field: &HeightField,
    hull: &Hull,
    pose: &Pose,
    flipped: bool,
    reach: f32,
    raw: &mut Vec<Raw>,
) {
    let (low, high) = (0..hull.vertex_count())
        .map(|v| pose * hull.point(v))
        .fold((Vec3::MAX, Vec3::MIN), |(low, high), p| {
            (low.min(p), high.max(p))
        });
    // The plan up to the field's top: the field's walk skips a cell wholly over its box.
    let under = Aabb::new(low, Vec3::new(high.x, field.root_aabb().maxs.y, high.z));
    let field_side = |manifold: &Raw| {
        if flipped {
            (manifold.subshape2, manifold.local_n2)
        } else {
            (manifold.subshape1, manifold.local_n1)
        }
    };
    // Parry gives one manifold per triangle its own walk of the field visits, in that walk's order
    // (`contact_manifolds_heightfield_shape`): cells by column, then row, each cell's left triangle
    // (id `column·rows + row`) before its right (that plus the cell count). This walk visits cells
    // in the same order, so one cursor over parry's manifolds finds each triangle's.
    let cells = (field.nrows() * field.ncols()) as u32;
    let walked = |id: u32| {
        if id < cells {
            2 * id
        } else {
            2 * (id - cells) + 1
        }
    };
    let parrys = raw.len();
    let mut next = 0;
    let mut buried = Vec::new();
    field.map_elements_in_local_aabb(&under, &mut |id, _| {
        while next < parrys && walked(field_side(&raw[next]).0) < walked(id) {
            next += 1;
        }
        let answered =
            next < parrys && field_side(&raw[next]).0 == id && !raw[next].points.is_empty();
        // The triangle as `triangle_at_id` builds it, a vertex bit-identical in every cell that
        // holds it: the walk builds a cell's far edge as its near edge plus a cell width, an ulp
        // off its neighbour's near edge.
        let triangle = field
            .triangle_at_id(id)
            .expect("the field walks only its own triangles");
        if answered || low.y > triangle.a.y.max(triangle.b.y).max(triangle.c.y) {
            return;
        }
        let facet = Facet::new(field, id, triangle);
        let deeper = &mut |corner: Corner| {
            if corner.depth < 0.0 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        };
        if facet.corners(hull, pose, deeper).is_continue() {
            return;
        }
        let mut corners = Vec::new();
        let _ = facet.corners(hull, pose, &mut |corner| {
            corners.push(corner);
            ControlFlow::Continue(())
        });
        buried.push((facet, corners));
    });
    buried.sort_unstable_by_key(|(t, _)| t.id);
    // Each supplement manifold's gradient, by `raw[parrys..]`'s order.
    let mut gradients = Vec::new();
    for (k, (t, corners)) in buried.iter().enumerate() {
        let given = |on| {
            buried[..k]
                .iter()
                .any(|(u, _)| u.gradient == t.gradient && u.holds(on))
        };
        let points = (corners.iter())
            .filter(|c| c.depth <= reach && !given(c.on))
            .map(|c| {
                TrackedContact::flipped(
                    c.position - t.normal * c.depth,
                    pose.inverse_transform_point(c.position),
                    PackedFeatureId::face(t.id | SUPPLEMENT),
                    c.feature,
                    c.depth,
                    flipped,
                )
            });
        let index = match gradients.iter().position(|&g| g == t.gradient) {
            Some(index) => parrys + index,
            None => {
                let (subshape1, subshape2) = if flipped { (0, t.id) } else { (t.id, 0) };
                let mut manifold = Raw::with_data(subshape1, subshape2, ());
                // The body's side: out of it, towards the field, in its own frame.
                let body_normal = -(pose.rotation.inverse() * t.normal);
                (manifold.local_n1, manifold.local_n2) = if flipped {
                    (body_normal, t.normal)
                } else {
                    (t.normal, body_normal)
                };
                raw.push(manifold);
                gradients.push(t.gradient);
                raw.len() - 1
            }
        };
        raw[index].points.extend(points);
    }
}

/// A shape the law answers, in its own frame.
enum Hull<'a> {
    /// Half extents.
    Cuboid(Vec3),
    Polyhedron(&'a ConvexPolyhedron),
}

/// A cuboid's faces: outward normal, vertex ring counter-clockwise about it, and the ring's edge
/// ids, the k-th from the k-th vertex to the next. Face `2a + s` is axis `a`'s face on side `s`
/// (1 positive); vertex `v` sets bit `a` on axis `a`'s positive side; an edge along axis `a` is
/// `4a` plus the bits of the other two axes' sides, the lesser axis's first.
static CUBOID_FACES: [(Vec3, [u32; 4], [u32; 4]); 6] = [
    (Vec3::NEG_X, [0, 4, 6, 2], [8, 6, 10, 4]),
    (Vec3::X, [1, 3, 7, 5], [5, 11, 7, 9]),
    (Vec3::NEG_Y, [0, 1, 5, 4], [0, 9, 2, 8]),
    (Vec3::Y, [2, 6, 7, 3], [10, 3, 11, 1]),
    (Vec3::NEG_Z, [0, 2, 3, 1], [4, 1, 5, 0]),
    (Vec3::Z, [4, 5, 7, 6], [2, 7, 3, 6]),
];

impl<'a> Hull<'a> {
    fn of(shape: &'a dyn Shape) -> Option<Self> {
        let hull = (shape.as_cuboid())
            .map(|cuboid| Self::Cuboid(cuboid.half_extents))
            .or_else(|| shape.as_convex_polyhedron().map(Self::Polyhedron))?;
        let (vertices, faces, edges) = (hull.vertex_count(), hull.face_count(), hull.edge_count());
        assert!(
            vertices + 3 * faces <= SUPPLEMENT && 3 * edges <= SUPPLEMENT,
            "a hull of {vertices} vertices, {faces} faces and {edges} edges: its corners' feature \
             codes reach the supplement bit"
        );
        Some(hull)
    }

    fn vertex_count(&self) -> u32 {
        match self {
            Self::Cuboid(_) => 8,
            Self::Polyhedron(hull) => hull.points().len() as u32,
        }
    }

    fn point(&self, v: u32) -> Vec3 {
        match self {
            Self::Cuboid(half) => {
                let sign = |axis: u32| if v >> axis & 1 == 1 { 1.0 } else { -1.0 };
                *half * Vec3::new(sign(0), sign(1), sign(2))
            }
            Self::Polyhedron(hull) => hull.points()[v as usize],
        }
    }

    fn face_count(&self) -> u32 {
        match self {
            Self::Cuboid(_) => 6,
            Self::Polyhedron(hull) => hull.faces().len() as u32,
        }
    }

    /// As [`CUBOID_FACES`].
    fn face(&self, f: u32) -> (Vec3, &[u32], &[u32]) {
        match self {
            Self::Cuboid(_) => {
                let (normal, ring, edges) = &CUBOID_FACES[f as usize];
                (*normal, &ring[..], &edges[..])
            }
            Self::Polyhedron(hull) => {
                let face = hull.faces()[f as usize];
                let first = face.first_vertex_or_edge as usize;
                let ring = first..first + face.num_vertices_or_edges as usize;
                (
                    face.normal,
                    &hull.vertices_adj_to_face()[ring.clone()],
                    &hull.edges_adj_to_face()[ring],
                )
            }
        }
    }

    fn edge_count(&self) -> u32 {
        match self {
            Self::Cuboid(_) => 12,
            Self::Polyhedron(hull) => hull.edges().len() as u32,
        }
    }

    /// The least face around vertex `v` that `admits`.
    fn first_face_at(&self, v: u32, admits: impl Fn(u32) -> bool) -> Option<u32> {
        match self {
            Self::Cuboid(_) => (0..3)
                .map(|axis| 2 * axis + (v >> axis & 1))
                .filter(|&f| admits(f))
                .min(),
            Self::Polyhedron(hull) => {
                let vertex = hull.vertices()[v as usize];
                let first = vertex.first_adj_face_or_edge as usize;
                let around = first..first + vertex.num_adj_faces_or_edge as usize;
                (hull.faces_adj_to_vertex()[around].iter().copied())
                    .filter(|&f| admits(f))
                    .min()
            }
        }
    }

    /// The two faces along edge `e`.
    fn edge_faces(&self, e: u32) -> [u32; 2] {
        match self {
            Self::Cuboid(_) => {
                let (axis, sides) = (e / 4, e % 4);
                let [b, c] = match axis {
                    0 => [1, 2],
                    1 => [0, 2],
                    _ => [0, 1],
                };
                [2 * b + (sides & 1), 2 * c + (sides >> 1)]
            }
            Self::Polyhedron(hull) => hull.edges()[e as usize].faces,
        }
    }
}

/// The vertical component of `(b − a) × (x − a)`: positive left of `a → b` seen from above.
fn cross(a: Vec3, b: Vec3, x: Vec3) -> f32 {
    let (edge, to_x) = (b - a, x - a);
    edge.z * to_x.x - edge.x * to_x.z
}

/// [`cross`] of `x` from the edge between the points `ends` of ids `ids`, taken from its lesser
/// id's end and negated when `ids` runs the other way: the two faces or triangles that share an
/// edge compute exactly negated values, so their closed plans meet without a gap or an overlap.
fn side(ids: [u32; 2], ends: [Vec3; 2], x: Vec3) -> f32 {
    if ids[0] < ids[1] {
        cross(ends[0], ends[1], x)
    } else {
        -cross(ends[1], ends[0], x)
    }
}

/// Strictly on opposite sides.
fn opposite(a: f32, b: f32) -> bool {
    (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0)
}

/// The height over `x` of a lower face whose posed ring of `len` vertices `at` gives: a convex
/// combination of the vertex heights of the fan triangle that holds `x` best, by the plan areas
/// opposite each vertex (positive inside, the ring running clockwise seen from above). `None`
/// where the face has no area in plan there.
fn lift(len: usize, at: impl Fn(usize) -> Vec3, x: Vec3) -> Option<f32> {
    let least = |weights: &[f32; 3]| weights[0].min(weights[1]).min(weights[2]);
    let apex = at(0);
    let (weights, heights) = (1..len - 1)
        .map(|k| {
            let (a, b) = (at(k), at(k + 1));
            (
                [cross(a, b, x), cross(b, apex, x), cross(apex, a, x)].map(|s| -s),
                [apex.y, a.y, b.y],
            )
        })
        .max_by(|(u, _), (w, _)| least(u).total_cmp(&least(w)))?;
    let weights = weights.map(|weight| weight.max(0.0));
    let total: f32 = weights.iter().sum();
    (total > 0.0).then(|| {
        (weights.iter().zip(heights))
            .map(|(weight, height)| weight * height)
            .sum::<f32>()
            / total
    })
}

/// Where on its triangle a corner lies, by the triangle's node ids.
#[derive(Clone, Copy)]
enum Boundary {
    Inside,
    Edge([u32; 2]),
    Node(u32),
}

#[derive(Clone, Copy)]
struct Corner {
    /// In the field's frame.
    position: Vec3,
    /// Signed distance to the triangle's plane (m), negative under it.
    depth: f32,
    /// The body side's feature id.
    feature: PackedFeatureId,
    on: Boundary,
}

/// A terrain triangle under a body.
struct Facet {
    id: u32,
    ends: [Vec3; 3],
    /// Its vertices' node ids.
    nodes: [u32; 3],
    /// Its face normal, up.
    normal: Vec3,
    /// Its samples' height gradient over the grid, per sample along the rows and the columns: two
    /// triangles sharing a point are one plane exactly when their gradients are equal. Exact in
    /// `f64`, each component being a difference of two `f32` samples, while the samples' nonzero
    /// exponents span at most 29 binades, and to `f64`'s rounding of the heights past that.
    gradient: [f64; 2],
}

impl Facet {
    fn new(field: &HeightField, id: u32, triangle: Triangle) -> Self {
        let nodes = field
            .triangle_vids_at_id(id)
            .expect("the field walks only its own triangles");
        let rows = field.heights().nrows();
        let [a, b, c] = nodes.map(|node| {
            let (row, column) = (node as usize % rows, node as usize / rows);
            let height = f64::from(field.heights()[(row, column)]);
            [row as f64, column as f64, height]
        });
        let [d, e] = [b, c].map(|p| [p[0] - a[0], p[1] - a[1], p[2] - a[2]]);
        // Unit steps across a cell: the triangle's plan area over the grid is a half, `det` ±1.
        let det = d[0] * e[1] - e[0] * d[1];
        Self {
            id,
            ends: [triangle.a, triangle.b, triangle.c],
            nodes,
            normal: triangle
                .normal()
                .expect("a heightfield triangle has area in plan"),
            gradient: [
                (d[2] * e[1] - e[2] * d[1]) / det,
                (d[0] * e[2] - e[0] * d[2]) / det,
            ],
        }
    }

    /// [`side`] of `x` from edge `k`, positive inside: the ring runs counter-clockwise seen from
    /// above.
    fn inside(&self, k: usize, x: Vec3) -> f32 {
        let ends = [k, (k + 1) % 3];
        side(ends.map(|i| self.nodes[i]), ends.map(|i| self.ends[i]), x)
    }

    fn edge(&self, k: usize) -> Boundary {
        let [a, b] = [self.nodes[k], self.nodes[(k + 1) % 3]];
        Boundary::Edge([a.min(b), a.max(b)])
    }

    /// Where `x` lies on the closed triangle in plan; `None` outside it.
    fn boundary(&self, x: Vec3) -> Option<Boundary> {
        let sides = [0, 1, 2].map(|k| self.inside(k, x));
        if sides.iter().any(|&s| s < 0.0) {
            return None;
        }
        Some(match sides.map(|s| s == 0.0) {
            [true, true, _] => Boundary::Node(self.nodes[1]),
            [_, true, true] => Boundary::Node(self.nodes[2]),
            [true, _, true] => Boundary::Node(self.nodes[0]),
            [true, false, false] => self.edge(0),
            [false, true, false] => self.edge(1),
            [false, false, true] => self.edge(2),
            [false, false, false] => Boundary::Inside,
        })
    }

    /// Whether this triangle has the edge or the vertex `on`.
    fn holds(&self, on: Boundary) -> bool {
        match on {
            Boundary::Inside => false,
            Boundary::Edge([a, b]) => self.nodes.contains(&a) && self.nodes.contains(&b),
            Boundary::Node(w) => self.nodes.contains(&w),
        }
    }

    /// Each corner of `hull` (posed by `pose`) over this triangle, once, to `emit` until it breaks.
    fn corners(
        &self,
        hull: &Hull,
        pose: &Pose,
        emit: &mut impl FnMut(Corner) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let point = |v: u32| pose * hull.point(v);
        let lower = |f: u32| (pose.rotation * hull.face(f).0).y < 0.0;
        let faces = move || (0..hull.face_count()).filter(move |&f| lower(f));
        let corner = |position: Vec3, feature, on| Corner {
            position,
            depth: (position - self.ends[0]).dot(self.normal),
            feature,
            on,
        };
        for f in faces() {
            let (_, ring, edges) = hull.face(f);
            for (k, (&v, &e)) in ring.iter().zip(edges).enumerate() {
                let at = point(v);
                if hull.first_face_at(v, lower) == Some(f)
                    && let Some(on) = self.boundary(at)
                {
                    emit(corner(at, PackedFeatureId::vertex(v | SUPPLEMENT), on))?;
                }
                if hull.edge_faces(e).into_iter().filter(|&g| lower(g)).min() != Some(f) {
                    continue;
                }
                let w = ring[(k + 1) % ring.len()];
                let ids = [v.min(w), v.max(w)];
                let [a, b] = ids.map(point);
                for t in 0..3 {
                    let (at_a, at_b) = (self.inside(t, a), self.inside(t, b));
                    let [from, to] = [t, (t + 1) % 3].map(|i| self.ends[i]);
                    if opposite(at_a, at_b)
                        && opposite(side(ids, [a, b], from), side(ids, [a, b], to))
                    {
                        let feature = PackedFeatureId::edge((3 * e + t as u32) | SUPPLEMENT);
                        let q = a + (b - a) * (at_a / (at_a - at_b));
                        emit(corner(q, feature, self.edge(t)))?;
                    }
                }
            }
        }
        for (w, (&node, &id)) in self.ends.iter().zip(&self.nodes).enumerate() {
            // A node a hull vertex stands on is that vertex's corner.
            if faces().any(|f| {
                (hull.face(f).1.iter())
                    .any(|&v| matches!(self.boundary(point(v)), Some(Boundary::Node(n)) if n == id))
            }) {
                continue;
            }
            // A node under no lower face with area in plan there has no corner of its own.
            let Some((f, y)) = faces().find_map(|f| {
                let ring = hull.face(f).1;
                let len = ring.len();
                let over = (0..len).all(|k| {
                    let ids = [ring[k], ring[(k + 1) % len]];
                    side(ids, ids.map(point), node) <= 0.0
                });
                over.then(|| lift(len, |k| point(ring[k]), node).map(|y| (f, y)))?
            }) else {
                continue;
            };
            let code = hull.vertex_count() + 3 * f + w as u32;
            let feature = PackedFeatureId::vertex(code | SUPPLEMENT);
            emit(corner(
                Vec3::new(node.x, y, node.z),
                feature,
                Boundary::Node(id),
            ))?;
        }
        ControlFlow::Continue(())
    }
}
