//! The armour and the running gear of a tank cut by a plane that does not move, for the picture of a hit: as the tank stood
//! in the hit's record, in the record's frame. The game's damage model, game state only.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::AsyncComputeTaskPool;

use super::{Block, faceted};
use crate::damage_cam::{Stance, shapes};
use crate::kind::Kind;
use crate::tank_viewer::section::{self, CutPlane};

/// Cut once, away from the frame: 5 to 10 ms on one thread (MEASURED for the tanks shipped).
pub(crate) struct CutHull {
    kind: Kind,
    stance: Stance,
    by: CutPlane,
    kept: OnceLock<Vec<Kept>>,
}

/// What the plane leaves of all that is of one material.
pub(super) struct Kept {
    /// By its row in `materials.ron`.
    pub(super) matter: String,
    pub(super) body: Mesh,
    /// The faces cut into it.
    pub(super) face: Option<Mesh>,
}

impl CutHull {
    /// Begin to cut a tank of `kind` that stood so.
    pub(crate) fn begin(kind: Kind, stance: Stance, by: CutPlane) -> Arc<Self> {
        let kept = OnceLock::new();
        let hull = Arc::new(Self {
            kind,
            stance,
            by,
            kept,
        });
        let ahead = Arc::clone(&hull);
        let cut = async move { _ = ahead.kept() };
        AsyncComputeTaskPool::get().spawn(cut).detach();
        hull
    }

    /// Whoever comes before the cut is done waits for it, or makes it.
    pub(super) fn kept(&self) -> &[Kept] {
        self.kept.get_or_init(|| self.cut())
    }

    fn cut(&self) -> Vec<Kept> {
        let mut by_matter = BTreeMap::<&str, (Mesh, Option<Mesh>)>::new();
        for (matter, whole) in bodies(&self.kind, &self.stance) {
            let Some((kept, face)) = section::through(whole, matter, self.by) else {
                continue; // It is all away.
            };
            match by_matter.get_mut(matter) {
                None => _ = by_matter.insert(matter, (kept, face)),
                Some((bodies, faces)) => {
                    bodies.merge(&kept).expect(ALIKE);
                    match (faces, face) {
                        (Some(faces), Some(face)) => faces.merge(&face).expect(ALIKE),
                        (faces @ None, face) => *faces = face,
                        (Some(_), None) => (),
                    }
                }
            }
        }
        let kept = by_matter.into_iter().map(|(matter, (body, face))| Kept {
            matter: matter.to_owned(),
            body,
            face,
        });
        kept.collect()
    }
}

const ALIKE: &str = "bodies made alike have the same attributes";

/// Each body of the armour and the running gear of a tank of `kind` that stands so, by its row in `materials.ron`.
fn bodies<'a>(kind: &'a Kind, stance: &Stance) -> impl Iterator<Item = (&'a str, Mesh)> {
    let geometry = kind.body().geometry();
    let stands = shapes::nodes(kind, stance);
    let volumes = (geometry.ballistic_volumes.iter())
        .map(move |&at| (&geometry.nodes[at], stands[at]))
        .filter(move |(node, _)| Block::of(kind, &node.name).is_glass())
        .flat_map(|(node, stands)| {
            node.primitives.iter().map(move |body| {
                let matter = body.substance.as_ref().expect("a round meets matter");
                (&*matter.name, drawn(&body.positions, &body.indices), stands)
            })
        });
    let root = shapes::hull_from_root(geometry);
    let tracks = kind.body().belts().strips().map(move |strip| {
        let whole = faceted(&strip.mesh.positions, &strip.mesh.indices);
        // As `drawn` lays a body out.
        let whole = whole.with_removed_attribute(Mesh::ATTRIBUTE_COLOR);
        (&*kind.sheet().track.substance, whole, root)
    });
    (volumes.chain(tracks)).map(|(matter, whole, stands)| {
        let stands = Transform::from_matrix(stands.into());
        (matter, whole.transformed_by(stands))
    })
}

/// A body as its model draws it: that splits a vertex at every sharp edge.
fn drawn(positions: &[[f32; 3]], indices: &[u32]) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions.to_vec())
        .with_inserted_indices(Indices::U32(indices.to_vec()))
        .with_computed_smooth_normals()
}

/// A body of the layout that a cut leaves, for the warm-up.
pub(super) fn layout() -> Mesh {
    drawn(&[Vec3::ZERO, Vec3::X, Vec3::Y].map(Into::into), &[0, 1, 2])
}

#[cfg(test)]
mod tests {
    use bevy::math::Affine3A;
    use bevy::mesh::VertexAttributeValues;

    use super::*;
    use crate::bake::MeshGeometry;

    /// Resolution: how far a corner of a cut may lie off its plane, metres: a face lies tenths of a millimetre over it, so
    /// that two materials in one place never flicker.
    const OFF: f32 = 1e-3;

    /// Where the corners of the triangles of `mesh` lie; one that a cut takes is left in the list without an area.
    fn corners(mesh: &Mesh) -> Vec<Vec3> {
        let Some(VertexAttributeValues::Float32x3(places)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("a mesh has places");
        };
        let corners: Vec<usize> = mesh.indices().expect("and corners").iter().collect();
        let triangles = corners.as_chunks::<3>().0.iter();
        let drawn = triangles.filter(|[a, b, _]| a != b);
        drawn.flatten().map(|&at| places[at].into()).collect()
    }

    /// Whoever looks at a cut tank sees nothing of it before the plane, and sees no way into its armour: something is
    /// left behind the plane, all of that lies behind it, and the faces lie in it. Fixture: every tank as it is built,
    /// through its middle and askew. Mutants: the other side kept; a face in the tank's place and not the plane's; no
    /// face.
    #[test]
    fn a_cut_tank_ends_at_the_plane() {
        AsyncComputeTaskPool::get_or_init(default);
        for kind in crate::kind::shipped_kinds() {
            for out in [Vec3::X, Vec3::new(1.0, 0.2, -0.4).normalize()] {
                let by = CutPlane { out, at: 0.1 };
                let hull = CutHull::begin(kind.share(), Stance::default(), by);
                let over = |at: Vec3| out.dot(at) - by.at;
                let (mut bodies, mut faces) = (0, 0);
                for kept in hull.kept() {
                    let of = &kept.matter;
                    let corners_left = corners(&kept.body);
                    bodies += corners_left.len();
                    let beyond = corners_left.into_iter().find(|&at| over(at) > OFF);
                    assert_eq!(beyond, None, "{}: {of} before the plane", kind.id());
                    for at in kept.face.iter().flat_map(corners) {
                        assert!(
                            over(at).abs() < OFF,
                            "{}: a face of {of} at {at}",
                            kind.id()
                        );
                        faces += 1;
                    }
                }
                assert!(bodies > 0 && faces > 0, "{}: {bodies}, {faces}", kind.id());
            }
        }
    }

    /// The armour of a cut tank stands as the record has it, as the components and the path in it do. Fixture: every tank
    /// with each servo turned by 10°, cut where nothing of it stands, against its volumes posed one by one and its tracks.
    /// Mutants: the tank at rest; its volumes on no node; no tracks.
    #[test]
    fn a_cut_tank_stands_as_it_was_met() {
        AsyncComputeTaskPool::get_or_init(default);
        let by = CutPlane {
            out: Vec3::X,
            at: 100.0,
        };
        let apart = |a: &[Vec3], b: &[Vec3]| a.iter().zip(b).any(|(a, b)| a.distance(*b) > OFF);
        for kind in crate::kind::shipped_kinds() {
            let geometry = kind.body().geometry();
            let posed = |stance: &Stance| {
                let stands = shapes::nodes(kind, stance);
                let mut by_matter = BTreeMap::<&str, Vec<Vec3>>::new();
                let mut stand = |matter, body: &MeshGeometry, stands: Affine3A| {
                    let of_it = corners(&drawn(&body.positions, &body.indices)).into_iter();
                    let of_it = of_it.map(|place| stands.transform_point3(place));
                    by_matter.entry(matter).or_default().extend(of_it);
                };
                for &at in &geometry.ballistic_volumes {
                    let node = &geometry.nodes[at];
                    if !Block::of(kind, &node.name).is_glass() {
                        continue;
                    }
                    for body in &node.primitives {
                        let matter = &body.substance.as_ref().expect("a round meets matter").name;
                        stand(matter, body, stands[at]);
                    }
                }
                for strip in kind.body().belts().strips() {
                    let matter = &kind.sheet().track.substance;
                    stand(matter, &strip.mesh, shapes::hull_from_root(geometry));
                }
                by_matter
            };
            let servos = kind.sheet().servos.keys();
            let stance = Stance {
                servo_deg: servos.map(|name| (name.clone(), 10.0)).collect(),
                ..default()
            };
            let (met, rest) = (posed(&stance), posed(&Stance::default()));
            let turned = met.iter().any(|(matter, met)| apart(met, &rest[matter]));
            assert!(turned, "{}: its servos carry no armour", kind.id());
            let hull = CutHull::begin(kind.share(), stance, by);
            assert_eq!(hull.kept().len(), met.len(), "{}", kind.id());
            for kept in hull.kept() {
                let (cut, met) = (corners(&kept.body), &met[&*kept.matter]);
                let as_met = cut.len() == met.len() && !apart(&cut, met);
                assert!(as_met, "{}: {} stands elsewhere", kind.id(), kept.matter);
            }
        }
    }
}
