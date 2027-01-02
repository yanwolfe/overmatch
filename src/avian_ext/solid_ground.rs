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
//!   T's vertices under the face, lifted to a convex combination of the face's vertex heights. Each
//!   is one corner of T: a hull vertex or edge belongs to its first lower face in face order; a T
//!   vertex a hull vertex stands on is that vertex's corner, and any other belongs to the first
//!   lower face over it with area in plan there. A corner's depth is its signed distance to T's
//!   plane, negative below it.
//! - T is buried when a corner's depth is negative. Its points are its corners whose depth is
//!   within the query's reach, in a manifold of its own after parry's, in the field's walk order,
//!   each anchored at its corner and at the foot of its depth on T's plane, along T's face normal
//!   (up). A corner on an edge or a vertex that buried triangles share is a point of each one the
//!   field's walk visits, as parry's own manifolds are per triangle, and the solver's passes share
//!   the push between them. The walk's range is half-open, so it skips a triangle the body meets
//!   only at its bit-exact plan extreme; the visited side still gives the corner.
//! - Every point's feature ids carry [`SUPPLEMENT`]: the terrain side is T's face, the body side its
//!   corner's feature (vertex v; edge e crossing T's edge k as 3e + k; T's vertex w under face f as
//!   N + 3f + w, N the body's vertex count). Unique in the pair in either order, so a point's warm
//!   start follows it and no other (`contact_match`) where Avian matches: it skips a pair of more
//!   than four manifolds, which one manifold per buried triangle can make, and every point of such a
//!   pair starts cold.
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
use smallvec::SmallVec;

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
/// `pose`. Allocates nothing unless a triangle is buried or a hull whose [`Posed`] store spills
/// reaches the corner test.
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
    let triangle_of = |manifold: &Raw| {
        if flipped {
            manifold.subshape2
        } else {
            manifold.subshape1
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
    // Filled at the first corner test, so a pair that reaches none pays nothing for it.
    let mut posed = None;
    field.map_elements_in_local_aabb(&under, &mut |id, _| {
        while next < parrys && walked(triangle_of(&raw[next])) < walked(id) {
            next += 1;
        }
        let answered =
            next < parrys && triangle_of(&raw[next]) == id && !raw[next].points.is_empty();
        if answered {
            return;
        }
        // The triangle as `triangle_at_id` builds it, a vertex bit-identical in every cell that
        // holds it: the walk builds a cell's far edge as its near edge plus a cell width, an ulp
        // off its neighbour's near edge.
        let triangle = field
            .triangle_at_id(id)
            .expect("the field walks only its own triangles");
        if low.y > triangle.a.y.max(triangle.b.y).max(triangle.c.y) {
            return;
        }
        let t = Facet::new(field, id, triangle);
        let posed = posed.get_or_insert_with(|| Posed::of(hull, pose));
        if posed.clears(&t) {
            return;
        }
        let deeper = &mut |corner: Corner| {
            if corner.depth < 0.0 {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        };
        if t.corners(hull, posed, deeper).is_continue() {
            return;
        }
        let (subshape1, subshape2) = if flipped { (0, id) } else { (id, 0) };
        let mut manifold = Raw::with_data(subshape1, subshape2, ());
        // The body's side: out of it, towards the field, in its own frame.
        let body_normal = -(pose.rotation.inverse() * t.normal);
        (manifold.local_n1, manifold.local_n2) = if flipped {
            (body_normal, t.normal)
        } else {
            (t.normal, body_normal)
        };
        let _ = t.corners(hull, posed, &mut |c| {
            if c.depth <= reach {
                manifold.points.push(TrackedContact::flipped(
                    c.position - t.normal * c.depth,
                    pose.inverse_transform_point(c.position),
                    PackedFeatureId::face(id | SUPPLEMENT),
                    c.feature,
                    c.depth,
                    flipped,
                ));
            }
            ControlFlow::Continue(())
        });
        raw.push(manifold);
    });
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

/// Resolution: the vertices a [`Posed`] store holds inline, for cost alone: a hull with more
/// spills to the heap once per pair and gets the same contacts. Every hull counted at a corner
/// test in the two rehearsal drives fits; the largest has 72 (MEASURED,
/// `.agents/scratch/terrain-pose-once-report.md`).
const POSED_VERTICES: usize = 72;
/// Resolution: the faces a [`Posed`] store holds inline, as [`POSED_VERTICES`]; the most those
/// hulls have is 41 (MEASURED, same report).
const POSED_FACES: usize = 41;

/// Resolution: the gap (m) from which a plane between a hull and a triangle stands for the corner
/// test: far over the rounding of a corner's depth at the field's coordinates (an ulp of 1 km is
/// 0.06 mm), so the corner test could not have read it otherwise.
const CLEAR: f32 = 0.01;

/// A hull posed in the field's frame, once per pair, for every triangle's test to read: each vertex
/// as the bounds fold poses it, each face's outward normal, and how far the hull reaches along
/// that, once a triangle has asked.
struct Posed {
    points: SmallVec<[Vec3; POSED_VERTICES]>,
    normals: SmallVec<[Vec3; POSED_FACES]>,
    reaches: SmallVec<[Option<f32>; POSED_FACES]>,
}

impl Posed {
    fn of(hull: &Hull, pose: &Pose) -> Self {
        Self {
            points: (0..hull.vertex_count())
                .map(|v| pose * hull.point(v))
                .collect(),
            normals: (0..hull.face_count())
                .map(|f| pose.rotation * hull.face(f).0)
                .collect(),
            reaches: (0..hull.face_count()).map(|_| None).collect(),
        }
    }

    fn lower(&self, f: u32) -> bool {
        self.normals[f as usize].y < 0.0
    }

    /// Whether a plane parts the hull from triangle `t` under it, `t`'s own or a lower face's: no
    /// corner over `t` is then below it. On a slope this answers for nearly every triangle that
    /// stands higher than the hull's lowest point, at a fraction of the corner test's cost.
    fn clears(&mut self, t: &Facet) -> bool {
        let points = &self.points;
        points.iter().all(|&p| t.depth(p) >= CLEAR)
            || (self.normals.iter().zip(&mut self.reaches))
                .filter(|(normal, _)| normal.y < 0.0)
                .any(|(&normal, reach)| {
                    let reach = *reach.get_or_insert_with(|| {
                        points
                            .iter()
                            .map(|p| p.dot(normal))
                            .fold(f32::MIN, f32::max)
                    });
                    t.ends.iter().all(|end| end.dot(normal) - reach >= CLEAR)
                })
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

struct Corner {
    /// In the field's frame.
    position: Vec3,
    /// [`Facet::depth`].
    depth: f32,
    /// The body side's feature id.
    feature: PackedFeatureId,
}

/// A terrain triangle under a body.
struct Facet {
    ends: [Vec3; 3],
    /// Its vertices' node ids.
    nodes: [u32; 3],
    /// Its face normal, up.
    normal: Vec3,
}

impl Facet {
    fn new(field: &HeightField, id: u32, triangle: Triangle) -> Self {
        Self {
            ends: [triangle.a, triangle.b, triangle.c],
            nodes: field
                .triangle_vids_at_id(id)
                .expect("the field walks only its own triangles"),
            normal: triangle
                .normal()
                .expect("a heightfield triangle has area in plan"),
        }
    }

    /// Signed distance of `x` to the triangle's plane (m), negative under it.
    fn depth(&self, x: Vec3) -> f32 {
        (x - self.ends[0]).dot(self.normal)
    }

    /// [`side`] of `x` from edge `k`, positive inside: the ring runs counter-clockwise seen from
    /// above.
    fn inside(&self, k: usize, x: Vec3) -> f32 {
        let ends = [k, (k + 1) % 3];
        side(ends.map(|i| self.nodes[i]), ends.map(|i| self.ends[i]), x)
    }

    /// Whether `x` lies on the closed triangle in plan.
    fn covers(&self, x: Vec3) -> bool {
        (0..3).all(|k| self.inside(k, x) >= 0.0)
    }

    /// Each corner of `hull` (posed as `posed`) over this triangle, once, to `emit` until it breaks.
    fn corners(
        &self,
        hull: &Hull,
        posed: &Posed,
        emit: &mut impl FnMut(Corner) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let point = |v: u32| posed.points[v as usize];
        let lower = |f: u32| posed.lower(f);
        let faces = move || (0..hull.face_count()).filter(move |&f| lower(f));
        let corner = |position: Vec3, feature| Corner {
            position,
            depth: self.depth(position),
            feature,
        };
        for f in faces() {
            let (_, ring, edges) = hull.face(f);
            for (k, (&v, &e)) in ring.iter().zip(edges).enumerate() {
                let at = point(v);
                if hull.first_face_at(v, lower) == Some(f) && self.covers(at) {
                    emit(corner(at, PackedFeatureId::vertex(v | SUPPLEMENT)))?;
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
                        emit(corner(q, feature))?;
                    }
                }
            }
        }
        for (w, &node) in self.ends.iter().enumerate() {
            let stands = |v: &u32| {
                let at = point(*v);
                (at.x, at.z) == (node.x, node.z)
            };
            if faces().any(|f| hull.face(f).1.iter().any(stands)) {
                continue;
            }
            let Some((f, y)) = faces().find_map(|f| {
                let ring = hull.face(f).1;
                let len = ring.len();
                let over = (0..len).all(|k| {
                    let ids = [ring[k], ring[(k + 1) % len]];
                    side(ids, ids.map(point), node) <= 0.0
                });
                over.then(|| lift(len, |k| point(ring[k]), node).map(|y| (f, y)))?
            }) else {
                continue; // Outside the body's plan, or under faces with no area in plan there.
            };
            let code = hull.vertex_count() + 3 * f + w as u32;
            let feature = PackedFeatureId::vertex(code | SUPPLEMENT);
            emit(corner(Vec3::new(node.x, y, node.z), feature))?;
        }
        ControlFlow::Continue(())
    }
}
