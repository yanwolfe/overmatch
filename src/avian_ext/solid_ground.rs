//! Solid ground: the terrain answers a body from under its surface. Parry answers a heightfield
//! one triangle at a time and from its front only, so a triangle a body has sunk far enough under
//! answers nothing and the body falls through. [`contacts`], the fork's `ContactSource`
//! (`OVERMATCH_PATCH.md`, "Contact source"), keeps parry's contacts bit for bit and adds, for each
//! triangle under the body that parry answered with no point and that the body is buried under,
//! the contact the solid gives: the body pushed out along the triangle's normal by its depth under
//! the triangle's plane. It declines every pair without a heightfield.
//!
//! The law, in the field's frame, for a body that is a cuboid or a convex polyhedron (any other
//! shape against the terrain is a bug):
//! - The body's lower envelope is its faces whose outward normal points down; a vertical face is
//!   not one of them. A face vertical to within the rounding of the body's pose is one or not as
//!   its posed normal rounds, and when it is, its upper edge adds corners at their own depths.
//! - Its corners over a triangle T are the vertices of each lower face's plan clipped to T's closed
//!   plan, lifted back onto the face: the face's vertices over T, its edges crossing T's edges, and
//!   T's vertices under the face. A corner's depth is its signed distance to T's plane, negative
//!   below it.
//! - T is buried when a corner's depth is negative. Its points are its corners whose depth is
//!   within the query's reach, each anchored at its corner and at the foot of its depth on T's
//!   plane, along T's face normal (up).
//! - A corner on an edge or a vertex that buried triangles of equal normal share is one point, the
//!   lowest-id triangle's (on an edge that is the triangle `HeightGrid::height_at` gives the edge);
//!   at a crease, where the normals differ, each triangle gives its own.
//! - Triangles of equal normal share one manifold, the others have one each, after parry's, in
//!   triangle-id order. Equal is per component, so the signed zeros of a level triangle's normal
//!   are one normal.
//! - Every point's feature ids carry [`SUPPLEMENT`]: the terrain side is T's face, the body side its
//!   corner's feature (vertex v; edge e crossing T's edge k as 3e + k; T's vertex w under face f as
//!   N + 3f + w, N the body's vertex count). Unique in the pair in either order, so a point's warm
//!   start follows it and no other (`contact_match`).
//!
//! The depth is to T's own plane, not the solid's least way out: at a ridge each plane lies on or
//! over the surface near it, and at a valley the solver's repeated passes reach the air between the
//! two planes. A wholly buried body pairs with the field because the field's bounds reach the
//! play-area floor (`terrain_grid::heightfield_collider`). Avian prunes, matches and hooks these
//! points as any other; the belt hook filters and grips them (`track::stop_contacts`).

use avian3d::collision::collider::contact_query::{
    convert_contact_manifolds, parry_contact_manifolds,
};
use avian3d::parry::bounding_volume::Aabb;
use avian3d::parry::math::Pose;
use avian3d::parry::query::TrackedContact;
use avian3d::parry::shape::{ConvexPolyhedron, HeightField, PackedFeatureId, Shape, Triangle};
use avian3d::prelude::{Collider, ContactManifold};
use bevy::math::{Quat, Vec3};

/// The bit every supplemented feature id sets: bit 29 of parry's 30-bit feature code, which no
/// parry id of these shapes reaches (it counts their features, far fewer than 2^29).
pub const SUPPLEMENT: u32 = 1 << 29;

type Raw = avian3d::parry::query::ContactManifold<(), ()>;

/// The fork's `ContactSource` for [`Collider`]: a pair with a heightfield gets parry's manifolds,
/// then the field's supplements, converted as Avian converts parry's; any other pair is declined.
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
    let hull = Hull::of(body.0.as_ref()).unwrap_or_else(|| {
        panic!(
            "solid ground answers a cuboid or a convex polyhedron against the terrain, and a {:?} \
             meets it: give the body one of those shapes or keep it off the terrain's layers",
            body.shape_type()
        )
    });
    let mut raw = Vec::new();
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

/// Appends to `raw`, after parry's manifolds, the points of every triangle of `field` under `hull`
/// (posed in the field's frame by `pose`) that parry answered with no point and `hull` is buried
/// under.
fn supplement(
    field: &HeightField,
    hull: &Hull,
    pose: &Pose,
    flipped: bool,
    reach: f32,
    raw: &mut Vec<Raw>,
) {
    let (low, high) = hull
        .points()
        .map(|point| pose * point)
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
    let mut envelope = None;
    let mut buried = Vec::new();
    field.map_elements_in_local_aabb(&under, &mut |id, _| {
        let answered = (raw.iter()).any(|m| field_side(m).0 == id && !m.points.is_empty());
        let triangle = field
            .triangle_at_id(id)
            .expect("the field walks only its own triangles");
        if answered || low.y > triangle.a.y.max(triangle.b.y).max(triangle.c.y) {
            return;
        }
        let nodes = field
            .triangle_vids_at_id(id)
            .expect("the field walks only its own triangles");
        let envelope = envelope.get_or_insert_with(|| Envelope::new(hull, pose));
        buried.extend(Buried::under(id, triangle, nodes, envelope));
    });
    buried.sort_unstable_by_key(|t| t.id);
    let parrys = raw.len();
    for (k, t) in buried.iter().enumerate() {
        assert!(
            t.id < SUPPLEMENT,
            "a terrain triangle's id {} reaches the supplement bit: the field has over 2^29 \
             triangles",
            t.id
        );
        let given = |on| {
            buried[..k]
                .iter()
                .any(|u| u.normal == t.normal && u.holds(on))
        };
        let points = (t.corners.iter())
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
        let index = match raw[parrys..]
            .iter()
            .position(|m| field_side(m).1 == t.normal)
        {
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
                raw.len() - 1
            }
        };
        raw[index].points.extend(points);
    }
}

/// A shape the law answers, in its own frame.
enum Hull<'a> {
    /// Half extents. Vertex `v` has bit 0, 1, 2 of `v` set where it is on the positive side of x, y,
    /// z.
    Cuboid(Vec3),
    Polyhedron(&'a ConvexPolyhedron),
}

/// A cuboid's faces: outward normal, vertex ring counter-clockwise about it, and the ring's edge
/// ids, the k-th from the k-th vertex to the next. An edge's id is 4·axis plus its two fixed
/// coordinate bits.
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
        (shape
            .as_cuboid()
            .map(|cuboid| Self::Cuboid(cuboid.half_extents)))
        .or_else(|| shape.as_convex_polyhedron().map(Self::Polyhedron))
    }

    fn vertex_count(&self) -> usize {
        match self {
            Self::Cuboid(_) => 8,
            Self::Polyhedron(hull) => hull.points().len(),
        }
    }

    fn points(&self) -> impl Iterator<Item = Vec3> + '_ {
        (0..self.vertex_count()).map(|v| match self {
            Self::Cuboid(half) => {
                let sign = |bit: usize| if v >> bit & 1 == 1 { 1.0 } else { -1.0 };
                *half * Vec3::new(sign(0), sign(1), sign(2))
            }
            Self::Polyhedron(hull) => hull.points()[v],
        })
    }

    fn edge_count(&self) -> usize {
        match self {
            Self::Cuboid(_) => 12,
            Self::Polyhedron(hull) => hull.edges().len(),
        }
    }

    /// Each face: outward normal, vertex ring counter-clockwise about it, and the ring's edge ids,
    /// the k-th from the k-th vertex to the next.
    fn faces(&self) -> Vec<(Vec3, &[u32], &[u32])> {
        match self {
            Self::Cuboid(_) => (CUBOID_FACES.iter())
                .map(|(normal, ring, edges)| (*normal, &ring[..], &edges[..]))
                .collect(),
            Self::Polyhedron(hull) => (hull.faces().iter())
                .map(|face| {
                    let first = face.first_vertex_or_edge as usize;
                    let ring = first..first + face.num_vertices_or_edges as usize;
                    (
                        face.normal,
                        &hull.vertices_adj_to_face()[ring.clone()],
                        &hull.edges_adj_to_face()[ring],
                    )
                })
                .collect(),
        }
    }
}

/// A hull's lower envelope, posed in the field's frame.
struct Envelope<'a> {
    /// Every vertex of the hull, posed.
    points: Vec<Vec3>,
    /// The faces whose outward normal points down: id, posed normal, vertex ring.
    faces: Vec<(u32, Vec3, &'a [u32])>,
    /// The vertices of those faces, each once.
    vertices: Vec<u32>,
    /// The edges of those faces, each once: id, and its vertices, the lesser first.
    edges: Vec<(u32, [u32; 2])>,
}

impl<'a> Envelope<'a> {
    fn new(hull: &'a Hull, pose: &Pose) -> Self {
        let points: Vec<Vec3> = hull.points().map(|point| pose * point).collect();
        let (mut seen_vertex, mut seen_edge) =
            (vec![false; points.len()], vec![false; hull.edge_count()]);
        let mut envelope = Self {
            points,
            faces: Vec::new(),
            vertices: Vec::new(),
            edges: Vec::new(),
        };
        for (face, (normal, ring, edges)) in hull.faces().into_iter().enumerate() {
            let normal = pose.rotation * normal;
            if normal.y >= 0.0 {
                continue;
            }
            envelope.faces.push((face as u32, normal, ring));
            for (k, (&v, &edge)) in ring.iter().zip(edges).enumerate() {
                if !std::mem::replace(&mut seen_vertex[v as usize], true) {
                    envelope.vertices.push(v);
                }
                if !std::mem::replace(&mut seen_edge[edge as usize], true) {
                    let w = ring[(k + 1) % ring.len()];
                    envelope.edges.push((edge, [v.min(w), v.max(w)]));
                }
            }
        }
        envelope
    }

    /// [`side`] of `x` from the hull's edge `from`–`to`.
    fn side(&self, [from, to]: [u32; 2], x: Vec3) -> f32 {
        side(
            [from, to],
            [self.points[from as usize], self.points[to as usize]],
            x,
        )
    }
}

/// The vertical component of `(end − start) × (x − start)` for the edge between the points `ends`
/// of ids `ids`, taken from its lesser id's end and negated when `ids` runs the other way: the two
/// faces or triangles that share an edge compute exactly negated values, so their closed plans
/// meet without a gap or an overlap. Positive left of a counter-clockwise ring seen from above.
fn side(ids: [u32; 2], ends: [Vec3; 2], x: Vec3) -> f32 {
    let (sign, [a, b]) = if ids[0] < ids[1] {
        (1.0, ends)
    } else {
        (-1.0, [ends[1], ends[0]])
    };
    let (edge, to_x) = (b - a, x - a);
    sign * (edge.z * to_x.x - edge.x * to_x.z)
}

/// Strictly on opposite sides.
fn opposite(a: f32, b: f32) -> bool {
    (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0)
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

/// A triangle the hull is buried under, with its corners.
struct Buried {
    id: u32,
    /// Its face normal, up.
    normal: Vec3,
    /// Its vertices' node ids.
    nodes: [u32; 3],
    corners: Vec<Corner>,
}

impl Buried {
    /// `triangle`, of id `id` and node ids `nodes`, if `envelope` is buried under it.
    fn under(id: u32, triangle: Triangle, nodes: [u32; 3], envelope: &Envelope) -> Option<Self> {
        let normal = triangle
            .normal()
            .expect("a heightfield triangle has area in plan");
        let ends = [triangle.a, triangle.b, triangle.c];
        let edge = |k: usize| [k, (k + 1) % 3];
        let node_pair = |k: usize| edge(k).map(|i| nodes[i]);
        // Positive inside the triangle, whose ring is counter-clockwise seen from above.
        let inside = |k: usize, x: Vec3| side(node_pair(k), edge(k).map(|i| ends[i]), x);
        let on_edge = |k: usize| {
            let [a, b] = node_pair(k);
            Boundary::Edge([a.min(b), a.max(b)])
        };
        let depth = |q: Vec3| (q - triangle.a).dot(normal);
        let mut corners = Vec::new();
        for &v in &envelope.vertices {
            let p = envelope.points[v as usize];
            let sides = [0, 1, 2].map(|k| inside(k, p));
            if sides.iter().any(|&s| s < 0.0) {
                continue;
            }
            let on = match sides.map(|s| s == 0.0) {
                [true, true, _] => Boundary::Node(nodes[1]),
                [_, true, true] => Boundary::Node(nodes[2]),
                [true, _, true] => Boundary::Node(nodes[0]),
                [true, false, false] => on_edge(0),
                [false, true, false] => on_edge(1),
                [false, false, true] => on_edge(2),
                [false, false, false] => Boundary::Inside,
            };
            corners.push(Corner {
                position: p,
                depth: depth(p),
                feature: PackedFeatureId::vertex(v | SUPPLEMENT),
                on,
            });
        }
        let first_face_code = envelope.points.len() as u32;
        for (w, &node) in ends.iter().enumerate() {
            // A lower face's ring is clockwise seen from above. A vertex on two faces' shared edge
            // is the first one's.
            let under = (envelope.faces.iter()).find(|(_, _, ring)| {
                (0..ring.len())
                    .all(|k| envelope.side([ring[k], ring[(k + 1) % ring.len()]], node) <= 0.0)
            });
            if let Some(&(face, normal, ring)) = under {
                let on_plane = envelope.points[ring[0] as usize];
                let rise = normal.x * (node.x - on_plane.x) + normal.z * (node.z - on_plane.z);
                let q = Vec3::new(node.x, on_plane.y - rise / normal.y, node.z);
                corners.push(Corner {
                    position: q,
                    depth: depth(q),
                    feature: PackedFeatureId::vertex(
                        (first_face_code + 3 * face + w as u32) | SUPPLEMENT,
                    ),
                    on: Boundary::Node(nodes[w]),
                });
            }
        }
        for &(hull_edge, ids) in &envelope.edges {
            let [a, b] = ids.map(|v| envelope.points[v as usize]);
            for k in 0..3 {
                let (at_a, at_b) = (inside(k, a), inside(k, b));
                let [from, to] = edge(k).map(|i| ends[i]);
                if !opposite(at_a, at_b)
                    || !opposite(envelope.side(ids, from), envelope.side(ids, to))
                {
                    continue;
                }
                let q = a + (b - a) * (at_a / (at_a - at_b));
                corners.push(Corner {
                    position: q,
                    depth: depth(q),
                    feature: PackedFeatureId::edge((3 * hull_edge + k as u32) | SUPPLEMENT),
                    on: on_edge(k),
                });
            }
        }
        (corners.iter().any(|c| c.depth < 0.0)).then_some(Self {
            id,
            normal,
            nodes,
            corners,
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
}
