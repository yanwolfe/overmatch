//! A closed mesh cut by a plane: what of it stays, and the face cut into it.
//!
//! What stays keeps its triangles' places in the list, for `tank_surface` finds a triangle's sharp edges by its place:
//! one that goes leaves its place without an area, and of one that falls into two the second goes behind the last
//! ([`Kept::numbered`]).

use bevy::math::{DVec2, I64Vec2, Vec2Swizzles};
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use spade::handles::FixedVertexHandle;
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

/// Resolution: steps in a metre that the corners of a cut face are rounded to, about a micrometre. Two that lie
/// closer are one, and none is too small a number for the triangulation.
const STEPS: f64 = (1 << 20) as f64;

/// A plane in the world, or in the frame of a tank that is cut in its own. What lies farther out is away.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct CutPlane {
    /// The way out, a unit.
    pub(crate) out: Vec3,
    /// How far along it the plane lies, metres.
    pub(crate) at: f32,
}

impl CutPlane {
    /// Whether it takes away what lies at `place`.
    pub(crate) fn takes(self, place: Vec3) -> bool {
        self.out.dot(place) >= self.at
    }

    /// From where to where along `line` it leaves what is there; `None` where it takes the whole line away.
    pub(in crate::tank_viewer) fn leaves(self, line: Ray3d) -> Option<(f32, f32)> {
        let depth = self.at - self.out.dot(line.origin);
        let to_plane = depth / self.out.dot(*line.direction);
        match (depth >= 0.0, to_plane > 0.0) {
            (true, true) => Some((0.0, to_plane)),
            (true, false) => Some((0.0, f32::INFINITY)),
            (false, true) => Some((to_plane, f32::INFINITY)),
            (false, false) => None,
        }
    }
}

/// What a plane leaves of a mesh.
pub(super) enum Stays {
    Whole,
    Nothing,
    Part(Box<Kept>),
}

pub(super) struct Kept {
    pub(super) mesh: Mesh,
    /// Of which triangle of the whole mesh each one behind its last is. Those share no corner with others.
    behind: Vec<u32>,
    /// Round the cut faces, the steel on its left as the plane looks out; in the order of the mesh's triangles.
    pub(super) rim: Vec<Step>,
}

impl Kept {
    /// The mesh, each triangle behind the whole one's last telling the fragments which it is of: in the second UV set,
    /// one more than its number, and 0 on all others.
    pub(super) fn numbered(mut self) -> Mesh {
        let mut numbers = vec![[0.0, 0.0]; self.mesh.count_vertices()];
        let corners: Vec<usize> = (self.mesh.indices())
            .expect("a cut mesh has its indices")
            .iter()
            .collect();
        let first = corners.len() - 3 * self.behind.len();
        for (corners, nth) in corners[first..].as_chunks::<3>().0.iter().zip(self.behind) {
            for &corner in corners {
                numbers[corner][0] = (nth + 1) as f32;
            }
        }
        self.mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, numbers);
        self.mesh
    }
}

/// Where the plane cuts one triangle.
pub(super) struct Step {
    /// A corner of that triangle, which tells the bodies in one mesh apart.
    pub(super) by: u32,
    pub(super) ends: [Vec3; 2],
}

/// The cut face of a body: a flat mesh in the world, its front the way the plane looks out.
pub(super) struct Face {
    pub(super) corners: Vec<Vec3>,
    pub(super) triangles: Vec<[u32; 3]>,
}

/// Cut `mesh`, whose vertices stand at `places` in the world. What lies in the plane goes too, so that no triangle
/// lies along it.
pub(super) fn cut(mesh: &Mesh, places: &[Vec3], plane: CutPlane) -> Stays {
    let CutPlane { out, at } = plane;
    let over: Vec<f32> = places.iter().map(|place| out.dot(*place) - at).collect();
    let going = over.iter().filter(|over| **over >= 0.0).count();
    if going == 0 {
        return Stays::Whole;
    }
    if going == over.len() {
        return Stays::Nothing;
    }
    let mut new = New {
        places,
        over: &over,
        ends: Vec::new(),
    };
    let whole: Vec<u32> = match mesh.indices() {
        Some(indices) => indices.iter().map(|index| index as u32).collect(),
        None => (0..places.len() as u32).collect(),
    };
    let (whole, []) = whole.as_chunks::<3>() else {
        panic!("a tank's meshes are lists of triangles");
    };
    let mut kept = Vec::with_capacity(whole.len());
    let mut second = Vec::new();
    let mut behind = Vec::new();
    let mut rim = Vec::new();
    for (nth, &[a, b, c]) in whole.iter().enumerate() {
        let goes = |corner: u32| over[corner as usize] >= 0.0;
        // Turned so that the one corner that differs from the other two is the first.
        let [a, b, c] = match [goes(a), goes(b), goes(c)] {
            [false, false, false] => {
                kept.push([a, b, c]);
                continue;
            }
            [true, true, true] => {
                kept.push([a; 3]);
                continue;
            }
            [one, two, three] if two == three && one != two => [a, b, c],
            [one, two, three] if one == three && one != two => [b, c, a],
            _ => [c, a, b],
        };
        if goes(a) {
            kept.push([b, c, new.between(c, a)]);
            let (to, from) = (new.between(c, a), new.between(b, a));
            second.push([new.between(b, b), to, from]);
            behind.push(nth as u32);
            rim.push(Step {
                by: a,
                ends: [from, to].map(|end| new.place(end)),
            });
        } else {
            let (to, from) = (new.between(a, b), new.between(a, c));
            kept.push([a, to, from]);
            rim.push(Step {
                by: a,
                ends: [from, to].map(|end| new.place(end)),
            });
        }
    }
    kept.extend(second);
    let mut mesh = mesh.clone();
    for (attribute, values) in mesh.attributes_mut() {
        match values {
            VertexAttributeValues::Float32x2(values) => new.mix(values),
            VertexAttributeValues::Float32x3(values) => new.mix(values),
            VertexAttributeValues::Float32x4(values) => new.mix(values),
            // The number of something: the same at every corner of a triangle.
            VertexAttributeValues::Uint32(values) => {
                for end in &new.ends {
                    values.push(values[end.stays as usize]);
                }
            }
            _ => panic!("no tank's mesh carries a `{}` of this kind", attribute.name),
        }
    }
    mesh.insert_indices(Indices::U32(kept.into_flattened()));
    Stays::Part(Box::new(Kept { mesh, behind, rim }))
}

/// The corners a cut brings, behind the mesh's own.
struct New<'a> {
    places: &'a [Vec3],
    over: &'a [f32],
    ends: Vec<End>,
}

/// A corner between one that stays and one that goes.
struct End {
    stays: u32,
    goes: u32,
    /// How far from the one to the other it lies, 0 to 1.
    share: f32,
}

impl New<'_> {
    /// Where the edge from `stays` to `goes` meets the plane; between a corner and itself, that corner again. Always
    /// reckoned from the one that stays, so that both triangles at the edge meet in the very same point.
    fn between(&mut self, stays: u32, goes: u32) -> u32 {
        let (under, over) = (self.over[stays as usize], self.over[goes as usize]);
        let share = if stays == goes {
            0.0
        } else {
            under / (under - over)
        };
        self.ends.push(End { stays, goes, share });
        (self.places.len() + self.ends.len() - 1) as u32
    }

    fn place(&self, corner: u32) -> Vec3 {
        let end = &self.ends[corner as usize - self.places.len()];
        self.places[end.stays as usize].lerp(self.places[end.goes as usize], end.share)
    }

    fn mix<const N: usize>(&self, values: &mut Vec<[f32; N]>) {
        values.reserve(self.ends.len());
        for End { stays, goes, share } in &self.ends {
            let (stays, goes) = (values[*stays as usize], values[*goes as usize]);
            values.push(std::array::from_fn(|at| {
                stays[at] + (goes[at] - stays[at]) * share
            }));
        }
    }
}

type Plan = ConstrainedDelaunayTriangulation<Point2<f64>>;

impl Face {
    /// All that the steps of `rim` wind round. A mesh may be several bodies pushed into one another, whose rims
    /// cross: a point is in the steel where they wind round it at all, however often.
    pub(super) fn within(rim: &[Step], plane: CutPlane) -> Self {
        let CutPlane { out, at } = plane;
        let right = out.any_orthonormal_vector();
        let up = out.cross(right);
        let flat = |at: Vec3| {
            let along = |axis: Vec3| (axis.as_dvec3().dot(at.as_dvec3()) * STEPS).round() as i64;
            I64Vec2::new(along(right), along(up))
        };
        let mut ids = HashMap::<I64Vec2, usize>::default();
        let mut points = Vec::new();
        let mut id = |at: I64Vec2| {
            *ids.entry(at).or_insert_with(|| {
                points.push(Point2::new(at.x as f64, at.y as f64));
                points.len() - 1
            })
        };
        let rim: Vec<[I64Vec2; 2]> = (rim.iter().map(|step| step.ends.map(flat)))
            .filter(|[from, to]| from != to)
            .collect();
        let steps: Vec<[usize; 2]> = rim.iter().map(|step| step.map(&mut id)).collect();
        let mut ends = vec![0; points.len()];
        for &[from, to] in &steps {
            ends[from] += 1;
            ends[to] -= 1;
        }
        assert!(
            ends.iter().all(|end| *end == 0),
            "the tank build refuses a mesh that is not closed, and the writer of the inside one that is not of the crew"
        );
        const FITS: &str = "steps of a micrometre within a tank are numbers a triangulation takes";
        let mut crossing = Vec::new();
        let mut plan =
            Plan::try_bulk_load_cdt(points, steps, |step| crossing.push(step)).expect(FITS);
        for step in crossing {
            let [from, to] = step.map(FixedVertexHandle::from_index);
            plan.add_constraint_and_split(from, to, |at| at);
        }
        let height = out * at;
        let corners = (plan.vertices())
            .map(|corner| {
                let there = corner.position();
                height + right * (there.x / STEPS) as f32 + up * (there.y / STEPS) as f32
            })
            .collect();
        // What no rim parts is in the steel or out of it together.
        let mut fields = Vec::new();
        let mut seen = vec![false; plan.num_all_faces()];
        for start in plan.inner_faces() {
            if std::mem::replace(&mut seen[start.fix().index()], true) {
                continue;
            }
            let mut field = Field::default();
            let mut open = vec![start];
            while let Some(triangle) = open.pop() {
                field.take(triangle.vertices().map(|corner| {
                    let at = corner.position();
                    (corner.fix().index() as u32, DVec2::new(at.x, at.y))
                }));
                for edge in triangle.adjacent_edges() {
                    let beyond = edge.rev().face().as_inner();
                    let Some(beyond) = beyond.filter(|_| !edge.is_constraint_edge()) else {
                        continue;
                    };
                    if !std::mem::replace(&mut seen[beyond.fix().index()], true) {
                        open.push(beyond);
                    }
                }
            }
            fields.push(field);
        }
        wind(&rim, &mut fields);
        let steel = fields.into_iter().filter(|field| field.winds != 0);
        Self {
            corners,
            triangles: steel.flat_map(|field| field.triangles).collect(),
        }
    }
}

/// Triangles that no rim parts.
#[derive(Default)]
struct Field {
    triangles: Vec<[u32; 3]>,
    /// Twice the area of the largest, and its middle: well off every rim.
    largest: f64,
    middle: DVec2,
    /// How often the rim winds round them.
    winds: i32,
}

impl Field {
    fn take(&mut self, corners: [(u32, DVec2); 3]) {
        let [a, b, c] = corners.map(|(_, at)| at);
        let area = (b - a).perp_dot(c - a);
        if area > self.largest {
            (self.largest, self.middle) = (area, (a + b + c) / 3.0);
        }
        self.triangles.push(corners.map(|(corner, _)| corner));
    }
}

/// Count how often `rim` winds round each field: each step at those alone that lie beside it, which are few along the
/// longer way of the face.
fn wind(rim: &[[I64Vec2; 2]], fields: &mut [Field]) {
    let ends = || rim.iter().flatten().copied();
    let long = ends().fold(I64Vec2::MIN, I64Vec2::max) - ends().fold(I64Vec2::MAX, I64Vec2::min);
    // Mirrored, all winds the other way round: as often.
    let turned = |at: DVec2| if long.x > long.y { at.yx() } else { at };
    fields.sort_by(|one, other| {
        let [one, other] = [one, other].map(|field| turned(field.middle).y);
        one.total_cmp(&other)
    });
    for step in rim {
        let [from, to] = step.map(|end| turned(end.as_dvec2()));
        let first = fields.partition_point(|field| turned(field.middle).y < from.y.min(to.y));
        for field in &mut fields[first..] {
            let at = turned(field.middle);
            if at.y >= from.y.max(to.y) {
                break;
            }
            let is_left = (from - at).perp_dot(to - at) > 0.0;
            match (from.y < to.y, is_left) {
                (true, true) => field.winds += 1,
                (false, false) => field.winds -= 1,
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::asset::RenderAssetUsages;
    use bevy::math::DVec3;
    use bevy::mesh::PrimitiveTopology;

    use super::*;
    use crate::geometry_lod::certificate;

    fn made(places: Vec<Vec3>, corners: Vec<u32>) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_indices(Indices::U32(corners))
    }

    /// Fixture: closed boxes in one mesh, each from corner to corner.
    fn boxes(boxes: &[[Vec3; 2]]) -> (Mesh, Vec<Vec3>) {
        let (mut places, mut corners) = (Vec::new(), Vec::new());
        for &[least, most] in boxes {
            let first = places.len() as u32;
            places.extend((0..8).map(|nth| {
                let far = BVec3::new(nth & 1 != 0, nth & 2 != 0, nth & 4 != 0);
                Vec3::select(far, most, least)
            }));
            // Counter-clockwise from outside.
            for [a, b, c, d] in [
                [0, 4, 6, 2],
                [1, 3, 7, 5],
                [0, 1, 5, 4],
                [2, 6, 7, 3],
                [0, 2, 3, 1],
                [4, 5, 7, 6],
            ] {
                corners.extend([a, b, c, a, c, d].map(|corner| first + corner));
            }
        }
        (made(places.clone(), corners), places)
    }

    fn part(mesh: &Mesh, places: &[Vec3], plane: CutPlane) -> Kept {
        match cut(mesh, places, plane) {
            Stays::Part(kept) => *kept,
            Stays::Whole => panic!("whole"),
            Stays::Nothing => panic!("nothing"),
        }
    }

    /// The area of `triangles` as seen against `out`: less for each that faces away.
    fn area(corners: &[Vec3], triangles: &[[u32; 3]], out: Vec3) -> f32 {
        let area = triangles.iter().map(|triangle| {
            let [a, b, c] = triangle.map(|corner| corners[corner as usize]);
            (b - a).cross(c - a).dot(out) / 2.0
        });
        area.sum()
    }

    fn triangles(mesh: &Mesh) -> (Vec<Vec3>, Vec<[u32; 3]>) {
        let places = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        let places = places.as_float3().unwrap().iter().map(|&at| at.into());
        let corners: Vec<u32> = (mesh.indices().unwrap().iter())
            .map(|corner| corner as u32)
            .collect();
        (places.collect(), corners.as_chunks::<3>().0.to_vec())
    }

    const UP: CutPlane = CutPlane {
        out: Vec3::Y,
        at: 0.5,
    };

    /// The cut face is what a saw would leave, whichever bodies are pushed into one another in one mesh: a player sees
    /// steel where any of them is, and a hole where a body is hollow. DERIVED areas. Mutants: in and out taken in turns,
    /// which leaves a gap where two bodies share a place; a hollow filled; a face that looks into the tank.
    #[test]
    fn the_cut_face_is_all_that_is_steel_there() {
        let crossing = [
            [Vec3::ZERO, Vec3::ONE],
            [Vec3::splat(0.5), Vec3::splat(1.5)],
        ];
        let (mesh, places) = boxes(&crossing);
        let plane = CutPlane { at: 0.75, ..UP };
        let face = Face::within(&part(&mesh, &places, plane).rim, plane);
        // Two squares of a metre that share a quarter.
        let shown = area(&face.corners, &face.triangles, Vec3::Y);
        assert!((shown - 1.75).abs() < 1e-4, "{shown}");

        // A box with a hollow: the inner one turned inside out.
        let hollow = [
            [Vec3::ZERO, Vec3::ONE],
            [Vec3::splat(0.25), Vec3::splat(0.75)],
        ];
        let (mut mesh, places) = boxes(&hollow);
        let Some(Indices::U32(corners)) = mesh.indices_mut() else {
            panic!("the fixture's own");
        };
        for triangle in &mut corners.as_chunks_mut::<3>().0[12..] {
            triangle.swap(1, 2);
        }
        let face = Face::within(&part(&mesh, &places, UP).rim, UP);
        let shown = area(&face.corners, &face.triangles, Vec3::Y);
        assert!((shown - 0.75).abs() < 1e-4, "{shown}");
    }

    /// Each mesh of a shipped tank as it stands at rest.
    fn shipped(id: &str) -> Vec<(Mesh, Vec<Vec3>)> {
        let root = crate::assets::asset_root();
        let path = certificate::member_path(&root, id, certificate::TrioMember::View);
        let gltf::Gltf { document, blob } = gltf::Gltf::open(&path).expect("the view glb opens");
        let blob = blob.expect("a glb holds its data");
        let roots = document.scenes().flat_map(|scene| scene.nodes());
        let mut open: Vec<_> = roots.map(|node| (node, Mat4::IDENTITY)).collect();
        let mut bodies = Vec::new();
        while let Some((node, above)) = open.pop() {
            let stands = above * Mat4::from_cols_array_2d(&node.transform().matrix());
            if let Some(mesh) = node.mesh() {
                for primitive in mesh.primitives() {
                    let reader = primitive.reader(|_| Some(&blob[..]));
                    let places = reader.read_positions().expect("it has places");
                    let places: Vec<Vec3> = places
                        .map(|at| stands.transform_point3(at.into()))
                        .collect();
                    let corners = reader.read_indices().expect("it is indexed").into_u32();
                    bodies.push((made(places.clone(), corners.collect()), places));
                }
            }
            open.extend(node.children().map(|child| (child, stands)));
        }
        bodies
    }

    /// Which of `triangles` a line from `at` along `out` goes through: how far along, and 1 for a back, -1 for a front.
    fn met(
        corners: &[Vec3],
        triangles: &[[u32; 3]],
        at: DVec3,
        out: DVec3,
    ) -> impl Iterator<Item = (f64, i32)> {
        triangles.iter().filter_map(move |triangle| {
            let [a, b, c] = triangle.map(|corner| corners[corner as usize].as_dvec3() - at);
            let past = |one: DVec3, other: DVec3| one.cross(other).dot(out);
            let sides = [past(b, c), past(c, a), past(a, b)];
            let way = if sides.iter().all(|&side| side > 0.0) {
                1
            } else if sides.iter().all(|&side| side < 0.0) {
                -1
            } else {
                return None;
            };
            let far = a * sides[0] + b * sides[1] + c * sides[2];
            Some((far.dot(out) / sides.iter().sum::<f64>(), way))
        })
    }

    /// The cut face of every body of every shipped tank is steel exactly where the body is, from each side and at several
    /// depths: their shells are pushed into one another as no fixture is. DERIVED the other way about, by the backs less the
    /// fronts that a line out of the tank meets from there. Mutants: as for the fixture's boxes.
    #[test]
    fn a_shipped_tank_is_steel_where_its_bodies_are() {
        // Resolution of the check: so near a rim, metres, either answer is right.
        const RIM: f64 = 2e-5;
        for id in crate::kind::shipped_tanks() {
            let bodies = shipped(id);
            let mut asked = 0;
            for out in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::Z, Vec3::NEG_Z] {
                let heights = bodies
                    .iter()
                    .flat_map(|(_, places)| places)
                    .map(|at| at.dot(out));
                let (near, far) = heights.fold((f32::MAX, f32::MIN), |(near, far), at| {
                    (near.min(at), far.max(at))
                });
                for depth in [0.2, 0.45, 0.7] {
                    let plane = CutPlane {
                        out,
                        at: far.lerp(near, depth),
                    };
                    for (mesh, places) in &bodies {
                        let Stays::Part(kept) = cut(mesh, places, plane) else {
                            continue;
                        };
                        let Some(first) = kept.rim.first() else {
                            continue;
                        };
                        let (_, whole) = triangles(mesh);
                        let face = Face::within(&kept.rim, plane);
                        let ends = kept.rim.iter().flat_map(|step| step.ends);
                        let (least, most) = ends
                            .fold((first.ends[0], first.ends[0]), |(a, b), at| {
                                (a.min(at), b.max(at))
                            });
                        for nth in 1..=6 {
                            // The numbers that fill a box most evenly, one place after another (Roberts, 2018).
                            let share = Vec3::new(0.8191725, 0.6710436, 0.5497005) * nth as f32;
                            let at = least + (most - least) * share.fract();
                            let (at, out) = (at.as_dvec3(), out.as_dvec3());
                            let at = at + out * (f64::from(plane.at) - at.dot(out));
                            let is_in = |at: DVec3| {
                                let met = met(places, &whole, at, out);
                                met.filter(|(far, _)| *far > 0.0)
                                    .map(|(_, way)| way)
                                    .sum::<i32>()
                                    != 0
                            };
                            let is_steel = met(&face.corners, &face.triangles, at, out)
                                .next()
                                .is_some();
                            asked += 1;
                            if is_in(at) != is_steel {
                                let (right, up) = out.any_orthonormal_pair();
                                let round =
                                    [right, -right, up, -up].map(|way| is_in(at + way * RIM));
                                assert!(
                                    round.contains(&is_steel),
                                    "{id}: at {at} against {out} the face is wrong"
                                );
                            }
                        }
                    }
                }
            }
            assert!(asked > 1000, "{id}: {asked} places");
        }
    }

    /// The worn paint finds a triangle's sharp edges by its place in the mesh, or by the number it brings. Mutants: a
    /// triangle that goes closes the gap it leaves, the half behind the last without its number or with a neighbour's.
    #[test]
    fn a_triangle_is_known_by_its_place_or_its_number() {
        let (mesh, places) = boxes(&[[Vec3::ZERO, Vec3::ONE]]);
        let (_, whole) = triangles(&mesh);
        let kept = part(&mesh, &places, UP).numbered();
        let (at, left) = triangles(&kept);
        let numbers = match kept.attribute(Mesh::ATTRIBUTE_UV_1).unwrap() {
            VertexAttributeValues::Float32x2(numbers) => numbers,
            _ => panic!("a UV is a pair"),
        };
        let normal = |places: &[Vec3], triangle: [u32; 3]| {
            let [a, b, c] = triangle.map(|corner| places[corner as usize]);
            (b - a).cross(c - a)
        };
        assert!(left.len() > whole.len(), "a side falls into two");
        for (place, &triangle) in left.iter().enumerate() {
            let [a, b, c] = triangle.map(|corner| numbers[corner as usize][0]);
            assert_eq!([a, a], [b, c]);
            let of = if a > 0.0 { a as usize - 1 } else { place };
            assert_eq!(a > 0.0, place >= whole.len());
            let (now, before) = (normal(&at, triangle), normal(&places, whole[of]));
            // One that is gone has no area.
            assert!(now == Vec3::ZERO || now.normalize().dot(before.normalize()) > 0.999);
            let [least, most] = [f32::min, f32::max].map(|pick| {
                let heights = triangle.map(|corner| at[corner as usize].y);
                heights.into_iter().reduce(pick).unwrap()
            });
            assert!(now == Vec3::ZERO || (least >= 0.0 && most <= UP.at + 1e-6));
        }
    }

    /// The label tells only what a player sees of a cut tank: a line of sight counts from where it comes in through the
    /// plane, and up to where it goes out. Mutants: a line kept whole, one cut off on the wrong side, one that never
    /// reaches the plane kept.
    #[test]
    fn a_line_of_sight_is_left_where_the_plane_leaves_the_tank() {
        // Fixture: all past one metre to the right is away.
        let plane = CutPlane {
            out: Vec3::X,
            at: 1.0,
        };
        let left = |from: f32, towards: Dir3| plane.leaves(Ray3d::new(Vec3::X * from, towards));
        assert_eq!(left(3.0, Dir3::NEG_X), Some((2.0, f32::INFINITY)), "in");
        assert_eq!(left(-1.0, Dir3::X), Some((0.0, 2.0)), "out");
        assert_eq!(
            left(-1.0, Dir3::Y),
            Some((0.0, f32::INFINITY)),
            "along, left"
        );
        assert_eq!(left(3.0, Dir3::X), None, "away from it");
        assert_eq!(left(3.0, Dir3::Y), None, "along, away");
    }
}
