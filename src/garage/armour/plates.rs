//! A tank's main plates as bodies a line can pass, in the tank's own frame, as it stands at rest.
//! They are the shapes the game's damage model reads, so what a player measures is what a round meets.

use avian3d::parry::query::{PointQuery, Ray, RayCullingMode};
use avian3d::parry::shape::TriMesh;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

use crate::kind::Kind;
use crate::spec::VolumeSpec;
use crate::substances::SubstanceRegistry;

/// Resolution: metres under which two faces of a plate that a line meets are one: far over what a place
/// a few metres off rounds to, far under the thinnest plate.
const APART: f32 = 1e-5;

/// One piece of steel: a closed shell, or several, its faces outwards (the bake's manifold gate).
pub(super) struct Plate {
    /// What a player reads it is called, and what it is made of.
    pub(super) name: String,
    pub(super) steel: String,
    body: TriMesh,
}

/// Where a line passes through a plate.
pub(super) struct Stretch {
    /// Its place in [`Plates`].
    pub(super) plate: usize,
    /// Metres along the line to where it goes in and to where it comes out.
    pub(super) enters: f32,
    pub(super) leaves: f32,
    /// The face it goes in by, outwards.
    face: Dir3,
}

pub(super) struct Plates(pub(super) Vec<Plate>);

impl Plates {
    pub(super) fn of(kind: &Kind) -> Self {
        let (geometry, sheet) = (kind.body().geometry(), kind.sheet());
        let nodes = geometry
            .ballistic_volumes
            .iter()
            .map(|&at| &geometry.nodes[at]);
        let main = nodes.filter(|node| matches!(sheet.volumes[&node.name], VolumeSpec::MainArmour));
        let plates = main.flat_map(|node| {
            node.primitives.iter().map(|part| {
                let substance = (part.substance.as_ref())
                    .expect("a volume of the sheet wears the registry's substances alone");
                let steel = (SubstanceRegistry::shipped_static().word(&substance.name))
                    .expect("`kind::words` refuses a main plate of a steel without a word");
                let place =
                    |&at: &[f32; 3]| node.root_position + node.root_rotation * Vec3::from(at);
                Plate {
                    name: kind.words().plate(&node.name).into(),
                    steel: steel.into(),
                    body: TriMesh::new(
                        part.positions.iter().map(place).collect(),
                        part.indices.as_chunks().0.to_vec(),
                    )
                    .expect("the bake admits whole triangles over a plate's own corners"),
                }
            })
        });
        Self(plates.collect())
    }

    /// Every stretch of steel `line` passes, in the order it goes into them.
    pub(super) fn along(&self, line: Ray3d) -> Vec<Stretch> {
        let mut stretches = Vec::new();
        for (nth, plate) in self.0.iter().enumerate() {
            let mut from = 0.0;
            while let Some((enters, face)) =
                plate.meets(line, from, RayCullingMode::IgnoreBackfaces)
            {
                // A line that only touches an edge goes in and never comes out.
                let Some(leaves) = plate.way_out(line, enters + APART) else {
                    break;
                };
                stretches.push(Stretch {
                    plate: nth,
                    enters,
                    leaves,
                    face,
                });
                from = leaves;
            }
        }
        stretches.sort_by(|a, b| a.enters.total_cmp(&b.enters));
        stretches
    }

    /// How thick the steel is where `line` goes into `stretch`, metres: straight in from the face there
    /// or, where that runs along the plate (a rim, a rounded lip), across it from the face nearest to the
    /// middle of that way. `None` where the way in slips out between two triangles.
    pub(super) fn thickness(&self, line: Ray3d, stretch: &Stretch) -> Option<f32> {
        let plate = &self.0[stretch.plate];
        let in_from_face = Ray3d::new(line.get_point(stretch.enters), -stretch.face);
        let straight = plate.way_out(in_from_face, APART)?;
        let middle = in_from_face.get_point(straight / 2.0);
        let nearest = plate.body.project_local_point(middle, false).point;
        let (towards, off) = Dir3::new_and_length(nearest - middle).ok()?;
        let across = off + plate.way_out(Ray3d::new(middle, -towards), 0.0)?;
        Some(straight.min(across))
    }
}

impl Plate {
    /// Where `line` first meets a face `culling` keeps, `from` metres along it or later, and that face.
    fn meets(&self, line: Ray3d, from: f32, culling: RayCullingMode) -> Option<(f32, Dir3)> {
        let ray = Ray::new(line.get_point(from), *line.direction);
        let hit = (self.body).cast_local_ray_with_culling(&ray, f32::MAX, culling)?;
        let face = Dir3::new(hit.normal).expect("the bake refuses a triangle without an area");
        Some((from + hit.time_of_impact, face))
    }

    /// How far along `line`, which is in the steel `from` metres along it, it comes out.
    fn way_out(&self, line: Ray3d, from: f32) -> Option<f32> {
        Some(self.meets(line, from, RayCullingMode::IgnoreFrontfaces)?.0)
    }

    pub(super) fn triangles(&self) -> impl Iterator<Item = [Vec3; 3]> {
        (self.body.triangles()).map(|corners| [corners.a, corners.b, corners.c])
    }

    /// The plate as it is drawn, each face flat.
    pub(super) fn mesh(&self) -> Mesh {
        let corners: Vec<Vec3> = self.triangles().flatten().collect();
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_computed_normals()
    }
}

/// Fixture: a plate `size` metres wide, high and deep, its middle at `at`.
#[cfg(test)]
pub(super) fn slab(size: Vec3, at: Vec3) -> Plate {
    let (corners, triangles) = avian3d::parry::shape::Cuboid::new(size / 2.0).to_trimesh();
    let corners = corners.into_iter().map(|corner| corner + at).collect();
    Plate {
        name: "Fixture".into(),
        steel: "steel".into(),
        body: TriMesh::new(corners, triangles).unwrap(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(from: Vec3, to: Vec3) -> Ray3d {
        Ray3d::new(from, Dir3::new(to - from).unwrap())
    }

    /// The label's two numbers: a plate is as thick as it is whichever way one looks at it, its rim
    /// included, and a round has more of it to pass at a slant. The player picks what to aim at by them.
    /// Mutants: a thickness taken along the line, one taken in from a rim's face, a stretch measured from
    /// the eye.
    #[test]
    fn a_plate_reads_its_thickness_from_anywhere_and_more_steel_at_a_slant() {
        // Fixture: 2 m wide and high, 0.1 m thick.
        let plates = Plates(vec![slab(vec3(2.0, 2.0, 0.1), Vec3::ZERO)]);
        let read = |line: Ray3d| {
            let stretches = plates.along(line);
            let [only] = &stretches[..] else {
                panic!("one plate, {} stretches", stretches.len());
            };
            let plain = plates.thickness(line, only).unwrap();
            (plain, only.leaves - only.enters)
        };
        let near = |(plain, seen): (f32, f32), passed: f32| {
            assert!((plain - 0.1).abs() < 1e-4, "{plain} m thick");
            assert!(
                (seen - passed).abs() < 1e-4,
                "{seen} m on the way, not {passed}"
            );
        };
        near(read(line(vec3(0.3, 0.2, 3.0), vec3(0.3, 0.2, 0.0))), 0.1);
        // 60 degrees off the face: twice as much.
        let slant = vec3(3.0_f32.sqrt(), 0.0, 1.0) * 3.0;
        near(read(line(slant, Vec3::ZERO)), 0.2);
        // On the rim, along the plate.
        near(read(line(vec3(3.0, 0.2, 0.0), vec3(0.0, 0.2, 0.0))), 2.0);
    }

    /// A line gives the steel in the order a round would meet it, whichever plate the tank lists first:
    /// the label names the first. Mutant: stretches in the plates' order.
    #[test]
    fn a_line_passes_the_plates_in_the_order_it_meets_them() {
        // Fixture: the far plate listed first, and a line that misses the third.
        let plates = Plates(vec![
            slab(vec3(2.0, 2.0, 0.1), Vec3::ZERO),
            slab(vec3(2.0, 2.0, 0.02), vec3(0.0, 0.0, 0.5)),
            slab(vec3(1.0, 1.0, 0.1), vec3(5.0, 0.0, 0.0)),
        ]);
        let passed = plates.along(line(vec3(0.3, 0.2, 3.0), vec3(0.3, 0.2, 0.0)));
        let order: Vec<usize> = passed.iter().map(|stretch| stretch.plate).collect();
        assert_eq!(order, [1, 0]);
        assert!(passed[0].leaves < passed[1].enters);
    }

    /// Every main plate of every tank a player can pick reads a thickness from a line drawn at it from
    /// outside, never more than the steel straight in: a plate whose shape a line could not pass would
    /// leave a hole in the armour view. Mutant: a plate built with its faces turned inwards.
    #[test]
    fn every_plate_of_every_tank_can_be_read() {
        for kind in crate::battle_mode::Lineup::of_every_shipped_kind().kinds() {
            let plates = Plates::of(kind);
            for (nth, plate) in plates.0.iter().enumerate() {
                let widest = |corners: &[Vec3; 3]| {
                    let [a, b, c] = *corners;
                    (b - a).cross(c - a).length()
                };
                let [a, b, c] = (plate.triangles())
                    .max_by(|one, other| widest(one).total_cmp(&widest(other)))
                    .expect("a plate has triangles");
                let outwards = (b - a).cross(c - a).normalize();
                let on_it = (a + b + c) / 3.0;
                let line = line(on_it + outwards * 0.001, on_it);
                let stretches = plates.along(line);
                let own = (stretches.iter().find(|stretch| stretch.plate == nth))
                    .unwrap_or_else(|| panic!("{}: {} is not met", kind.id(), plate.name));
                let plain = plates.thickness(line, own).unwrap();
                assert!(
                    plain > 0.0 && plain <= own.leaves - own.enters + 1e-4,
                    "{}: {} is {plain} m thick",
                    kind.id(),
                    plate.name
                );
            }
        }
    }
}
