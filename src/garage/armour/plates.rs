//! A tank's main plates as bodies a line can pass, in the tank's own frame, as it stands at rest.
//! They are the shapes the game's damage model reads, and a line meets them as a round's march does
//! ([`Body::passages`]), so what a player measures is what a round meets.

use bevy::prelude::*;

use crate::ballistics::{Body, Passage, VolumeMaterial};
use crate::kind::{Kind, words};
use crate::spec::VolumeSpec;
use crate::substances::SubstanceRegistry;

/// Resolution: metres under which a line that starts on a face starts in the steel behind it: far over
/// what a place a few metres off rounds to, far under the thinnest plate.
const APART: f32 = 1e-5;
/// Resolution: metres a line is followed to either side of where it starts: past every plate from any eye
/// in the room.
const REACH: f32 = 60.0;

/// One piece of steel: a closed shell, or several that may overlap (the bake's manifold gate).
pub(super) struct Plate {
    /// Of the tank's model.
    pub(super) node: String,
    /// What a player reads it is called, and what it is made of.
    pub(super) name: String,
    pub(super) steel: String,
    body: Body,
}

pub(super) struct Plates(pub(super) Vec<Plate>);

impl Plates {
    pub(super) fn of(kind: &Kind) -> Self {
        let (geometry, sheet) = (kind.body().geometry(), kind.sheet());
        let substances = SubstanceRegistry::shipped_static();
        let nodes = geometry
            .ballistic_volumes
            .iter()
            .map(|&at| &geometry.nodes[at]);
        let main = nodes.filter(|node| matches!(sheet.volumes[&node.name], VolumeSpec::MainArmour));
        let plates = main.flat_map(|node| {
            node.primitives.iter().map(|part| {
                let substance = (part.substance.as_ref())
                    .expect("a volume of the sheet wears the registry's substances alone");
                let steel = words::steel(&substance.name)
                    .expect("`Words::fit` refuses a main plate of a steel without a word");
                let (words, year) = (kind.words(), kind.id().year);
                let (spot, _) = words.plate(year, &node.name);
                Plate {
                    node: node.name.clone(),
                    name: words.part(&spot.part).name.clone(),
                    steel: steel.into(),
                    body: Body {
                        collider: part.trimesh_collider(),
                        surfaces: part.surfaces(),
                        material: (VolumeMaterial::of(substances, &substance.name))
                            .expect("the substance was resolved against the shipped registry"),
                        position: node.root_position,
                        rotation: node.root_rotation,
                    },
                }
            })
        });
        Self(plates.collect())
    }

    /// Every passage of `line` ahead of its origin, each with its plate's place here, in the order it goes
    /// into them.
    pub(super) fn along(&self, line: Ray3d) -> Vec<(usize, Passage)> {
        let mut passages: Vec<_> = (self.0.iter().enumerate())
            .flat_map(|(nth, plate)| {
                let through = plate.body.passages(line, REACH).into_iter();
                through.map(move |passage| (nth, passage))
            })
            .filter(|(_, passage)| passage.enters > 0.0)
            .collect();
        passages.sort_by(|(_, a), (_, b)| a.enters.total_cmp(&b.enters));
        passages
    }
}

impl Plate {
    /// How thick the steel is where `line` goes into it by `passage`, metres: straight in from the face
    /// there or, where that runs along the plate (a rim, a rounded lip), across it through the middle of
    /// that way, towards the face nearest to it. `None` where the way in slips out over an edge.
    pub(super) fn thickness(&self, line: Ray3d, passage: &Passage) -> Option<f32> {
        // Of the steel that holds the place `at` metres along a line.
        let matter = |line: Ray3d, at: f32| {
            let passages = self.body.passages(line, REACH);
            let held = (passages.iter()).find(|it| it.enters < at && at < it.leaves)?;
            Some(held.matter)
        };
        let in_from_face = Ray3d::new(line.get_point(passage.enters), -passage.face);
        let straight = matter(in_from_face, APART)?;
        let middle = in_from_face.get_point(straight / 2.0);
        let (collider, at, turned) = (&self.body.collider, self.body.position, self.body.rotation);
        let (nearest, _) = collider.project_point(at, turned, middle, false);
        let across = Dir3::new(nearest - middle).ok(); // A face of an overlapping shell can lie there.
        let across = across.and_then(|towards| matter(Ray3d::new(middle, towards), 0.0));
        Some(across.map_or(straight, |across| straight.min(across)))
    }

    pub(super) fn triangles(&self) -> impl Iterator<Item = [Vec3; 3]> {
        let (at, turned) = (self.body.position, self.body.rotation);
        let shape = self.body.collider.shape_scaled();
        let mesh = shape.as_trimesh().expect("a plate's body is a trimesh");
        (mesh.triangles()).map(move |corners| {
            [corners.a, corners.b, corners.c].map(|corner| at + turned * corner)
        })
    }
}

/// Fixture: one plate of blocks, each `size` metres wide, high and deep, its middle at `at`.
#[cfg(test)]
pub(super) fn slabs(blocks: &[(Vec3, Vec3)]) -> Plate {
    let (mut positions, mut indices) = (Vec::new(), Vec::new());
    for &(size, at) in blocks {
        let (corners, triangles) = avian3d::parry::shape::Cuboid::new(size / 2.0).to_trimesh();
        let first = positions.len() as u32;
        positions.extend(corners.into_iter().map(|corner| (corner + at).to_array()));
        indices.extend(triangles.into_iter().flatten().map(|corner| first + corner));
    }
    let shape = crate::bake::MeshGeometry {
        positions,
        indices,
        substance: None,
        colliders: default(),
    };
    Plate {
        node: "Fixture".into(),
        name: "Fixture".into(),
        steel: "steel".into(),
        body: Body {
            collider: shape.trimesh_collider(),
            surfaces: shape.surfaces(),
            material: VolumeMaterial::fixture(1000.0),
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
        },
    }
}

/// Fixture: a plate of one block.
#[cfg(test)]
pub(super) fn slab(size: Vec3, at: Vec3) -> Plate {
    slabs(&[(size, at)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(from: Vec3, to: Vec3) -> Ray3d {
        Ray3d::new(from, Dir3::new(to - from).unwrap())
    }

    /// The thickness and the steel on the way, of a line that passes `plate` once.
    fn read(plate: &Plate, line: Ray3d) -> (f32, f32) {
        let passages = plate.body.passages(line, REACH);
        let [only] = &passages[..] else {
            panic!("one passage, not {}", passages.len());
        };
        (plate.thickness(line, only).unwrap(), only.matter)
    }

    /// The label's two numbers: a plate is as thick as it is whichever way one looks at it, its rim
    /// included, and a round has more of it to pass at a slant. The player picks what to aim at by them.
    /// Mutants: a thickness taken along the line, one taken in from a rim's face, a passage measured from
    /// the eye.
    #[test]
    fn a_plate_reads_its_thickness_from_anywhere_and_more_steel_at_a_slant() {
        // Fixture: 2 m wide and high, 0.1 m thick.
        let plate = slab(vec3(2.0, 2.0, 0.1), Vec3::ZERO);
        let read = |line: Ray3d| read(&plate, line);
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

    /// Steel that several shells of a plate share is there once, and none of it is left out: a round pays for
    /// it so, and the cut shows it so. Fixture: two blocks 0.1 m thick that share 0.04 m, met square on from
    /// either side and at 60 degrees. Mutants: a passage that ends at the first face outwards, shells
    /// added up.
    #[test]
    fn overlapping_shells_of_a_plate_are_one_piece_of_steel() {
        let block = vec3(2.0, 2.0, 0.1);
        let plate = slabs(&[(block, Vec3::ZERO), (block, vec3(0.0, 0.0, 0.06))]);
        let slant = vec3(3.0_f32.sqrt(), 0.0, 1.0) * 3.0;
        for (from, to, passed) in [
            (vec3(0.3, 0.2, 3.0), vec3(0.3, 0.2, 0.0), 0.16),
            (vec3(0.3, 0.2, -3.0), vec3(0.3, 0.2, 0.0), 0.16),
            (slant, Vec3::ZERO, 0.32),
        ] {
            let (plain, seen) = read(&plate, line(from, to));
            assert!((plain - 0.16).abs() < 1e-4, "{plain} m thick from {from}");
            assert!(
                (seen - passed).abs() < 1e-4,
                "{seen} m on the way, not {passed}"
            );
        }
    }

    /// A line gives the steel in the order a round would meet it, whichever plate the tank lists first:
    /// the label names the first. Mutant: passages in the plates' order.
    #[test]
    fn a_line_passes_the_plates_in_the_order_it_meets_them() {
        // Fixture: the far plate listed first, and a line that misses the third.
        let plates = Plates(vec![
            slab(vec3(2.0, 2.0, 0.1), Vec3::ZERO),
            slab(vec3(2.0, 2.0, 0.02), vec3(0.0, 0.0, 0.5)),
            slab(vec3(1.0, 1.0, 0.1), vec3(5.0, 0.0, 0.0)),
        ]);
        let passed = plates.along(line(vec3(0.3, 0.2, 3.0), vec3(0.3, 0.2, 0.0)));
        let order: Vec<usize> = passed.iter().map(|(plate, _)| *plate).collect();
        assert_eq!(order, [1, 0]);
        assert!(passed[0].1.leaves < passed[1].1.enters);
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
                let mut faces: Vec<_> = plate.triangles().collect();
                faces.sort_by(|one, other| widest(other).total_cmp(&widest(one)));
                // The widest that lies in no other shell of the plate.
                let met = faces.iter().find_map(|&[a, b, c]| {
                    let outwards = (b - a).cross(c - a).normalize();
                    let on_it = (a + b + c) / 3.0;
                    let line = line(on_it + outwards * 0.001, on_it);
                    let mut passed = plates.along(line).into_iter();
                    let (_, own) = passed.find(|(plate, _)| *plate == nth)?;
                    (own.enters < 0.002).then_some((line, own))
                });
                let (line, own) =
                    met.unwrap_or_else(|| panic!("{}: {} is not met", kind.id(), plate.node));
                let plain = plate.thickness(line, &own).unwrap();
                assert!(
                    plain > 0.0 && plain <= own.matter + 1e-4,
                    "{}: {} is {plain} m thick",
                    kind.id(),
                    plate.node
                );
            }
        }
    }
}
