//! What a tank has outside as bodies a line can pass, and the air it closes in, in the tank's own frame. The
//! bodies are the shapes the game's damage model reads, and a line meets them as a round's march does
//! ([`Body::passages`]), so what a player measures is what a round meets.

use std::collections::BTreeSet;

use bevy::prelude::*;

use super::Class;
use crate::ballistics::{Body, Passage, Shape, VolumeMaterial, passages};
use crate::kind::words::Spot;
use crate::kind::{Kind, words};
use crate::substances::SubstanceRegistry;

/// Resolution: metres under which a line that starts on a face starts in the steel behind it: far over
/// what a place a few metres off rounds to, far under the thinnest plate.
const APART: f32 = 1e-5;
/// Resolution: metres a line is followed to either side of where it starts: past every plate from any eye
/// in the room.
const REACH: f32 = 60.0;

/// One piece of armour, or of what else a round meets outside: a closed shell, or several that may overlap
/// (the bake's manifold gate).
pub(super) struct Plate {
    pub(super) class: Class,
    /// Of the tank's model, or a track's name ([`crate::tank::belt`]).
    pub(super) node: String,
    /// The part of the tank it is; of a track, its first shoe.
    pub(super) spot: Spot,
    /// Its row in `materials.ron`.
    pub(super) substance: String,
    /// What a player reads it is called, and what it is made of.
    pub(super) name: String,
    pub(super) steel: String,
    body: Body,
}

/// A compartment.
pub(super) struct Air {
    pub(super) node: String,
    shape: Shape,
}

/// As they stand at rest until [`Self::stand`] tells otherwise.
pub(super) struct Plates {
    pub(super) steel: Vec<Plate>,
    pub(super) air: Vec<Air>,
}

/// What a line passes until it is in the tank.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Way {
    /// The thicknesses of the plates, and their steel on the line, metres: what two of them share is there once.
    pub(super) plain: f32,
    pub(super) seen: f32,
    /// Where it goes into steel and comes out of it, metres from the line's origin.
    pub(super) steel: Vec<(f32, f32)>,
}

impl Plates {
    pub(super) fn of(kind: &Kind) -> Self {
        let (geometry, sheet) = (kind.body().geometry(), kind.sheet());
        let substances = SubstanceRegistry::shipped_static();
        let (body, words) = (kind.body(), kind.words());
        let plate = |class, node: &str, part: &str, substance: &str, shape| {
            let (spot, _) =
                (words.piece(kind.id().year, part)).expect("what is outside is a part of the tank");
            let steel = words::matter(substance)
                .expect("a kind is refused with something outside of a matter without a word");
            Plate {
                class,
                node: node.to_owned(),
                name: words.part(&spot.part).name.clone(),
                spot,
                substance: substance.to_owned(),
                steel: steel.into(),
                body: Body {
                    shape,
                    material: (VolumeMaterial::of(substances, substance))
                        .expect("the substance was resolved against the shipped registry"),
                },
            }
        };
        let nodes = (geometry.ballistic_volumes.iter()).map(|&at| &geometry.nodes[at]);
        let outside = nodes.filter_map(|node| Some((node, Class::of(kind, &node.name)?)));
        let volumes = outside.flat_map(|(node, class)| {
            node.primitives.iter().map(move |part| {
                let substance = (part.substance.as_ref())
                    .expect("a volume of the sheet wears the registry's substances alone");
                (class, node, &*substance.name, Shape::of(part, node))
            })
        });
        let volumes = volumes.map(|(class, node, substance, shape)| {
            plate(class, &node.name, &node.name, substance, shape)
        });
        let track = &sheet.track;
        let belts = body.belts().strips().map(|strip| {
            let shape = Shape::at(&strip.mesh, Vec3::ZERO, Quat::IDENTITY);
            let shoe = &track.shoes[0].node;
            plate(Class::Gear, strip.name, shoe, &track.substance, shape)
        });
        let air = (sheet.compartments.keys()).flat_map(|name| {
            let shapes = Shape::all(&geometry.nodes[geometry.by_name[name]]);
            shapes.map(move |shape| Air {
                node: name.clone(),
                shape,
            })
        });
        Self {
            steel: volumes.chain(belts).collect(),
            air: air.collect(),
        }
    }

    /// Stand each piece and each compartment where its node is, in the tank's own frame; whether one has moved.
    pub(super) fn stand(
        &mut self,
        steel: impl IntoIterator<Item = Transform>,
        air: impl IntoIterator<Item = Transform>,
    ) -> bool {
        let steel = (self.steel.iter_mut().map(|plate| &mut plate.body.shape)).zip(steel);
        let air = (self.air.iter_mut().map(|air| &mut air.shape)).zip(air);
        steel.chain(air).fold(false, |moved, (shape, at)| {
            let stood = (shape.position, shape.rotation);
            (shape.position, shape.rotation) = (at.translation, at.rotation);
            moved || stood != (at.translation, at.rotation)
        })
    }

    /// Every passage of `line` ahead of its origin, each with its plate's place here, in the order it goes
    /// into them; of the plates that are `there` alone.
    pub(super) fn along(
        &self,
        line: Ray3d,
        there: impl Fn(&Plate) -> bool,
    ) -> Vec<(usize, Passage)> {
        let mut passages: Vec<_> = (self.steel.iter().enumerate())
            .filter(|(_, plate)| there(plate))
            .flat_map(|(nth, plate)| {
                let through = plate.body.passages(line, REACH).into_iter();
                through.map(move |passage| (nth, passage))
            })
            .filter(|(_, passage)| passage.enters > 0.0)
            .collect();
        passages.sort_by(|(_, a), (_, b)| a.enters.total_cmp(&b.enters));
        passages
    }

    /// What of `passed`, all that `line` meets plate by plate ([`Self::along`]), it passes until it is in.
    /// `None` where it never is, by the tank or through a track or a fender alone, and where it is in before
    /// it meets a plate: it starts in the tank, or a grille lets it by.
    pub(super) fn way(&self, line: Ray3d, passed: &[(usize, Passage)]) -> Option<Way> {
        let met: BTreeSet<usize> = passed.iter().map(|(nth, _)| *nth).collect();
        let met: Vec<&Body> = met.iter().map(|&nth| &self.steel[nth].body).collect();
        let mut steel = passages(&met, line, REACH);
        steel.retain(|piece| piece.enters > 0.0);
        let inside = self.inside(line, &steel)?;
        steel.retain(|piece| piece.enters < inside);
        if steel.is_empty() {
            return None;
        }
        let (mut plain, mut left) = (0.0, 0.0_f32);
        let before = passed.iter().filter(|(_, piece)| piece.enters < inside);
        for (place, (nth, piece)) in before.enumerate() {
            // At a sharp edge there is no steel straight in.
            let thick = self.steel[*nth].thickness(line, piece).unwrap_or(0.0);
            // The first is the one the label names. Of another the line may clip a mere edge.
            let thick = if place == 0 {
                thick
            } else {
                thick.min(piece.matter)
            };
            let own = (piece.leaves - left.max(piece.enters)).max(0.0);
            plain += thick * own / (piece.leaves - piece.enters);
            left = left.max(piece.leaves);
        }
        Some(Way {
            plain,
            seen: steel.iter().map(|piece| piece.matter).sum(),
            steel: (steel.iter())
                .map(|piece| (piece.enters, piece.leaves))
                .collect(),
        })
    }

    /// Where `line` is in: the first place ahead that lies in a compartment and in none of the `steel` on
    /// it. So a compartment's bound may lie anywhere in the plate that closes it in and changes no number.
    fn inside(&self, line: Ray3d, steel: &[Passage]) -> Option<f32> {
        let air: Vec<_> = (self.air.iter())
            .flat_map(|air| air.shape.spans(line, REACH))
            .collect();
        let holds = |at: f32, (from, to): (f32, f32)| from <= at + APART && at + APART < to;
        let mut at = 0.0;
        loop {
            if let Some(steel) = (steel.iter()).find(|it| holds(at, (it.enters, it.leaves))) {
                at = steel.leaves;
            } else if air.iter().any(|&span| holds(at, span)) {
                return Some(at);
            } else {
                let ahead = air.iter().map(|&(from, _)| from).filter(|&from| from > at);
                at = ahead.min_by(f32::total_cmp)?;
            }
        }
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
        let shape = &self.body.shape;
        let (nearest, _) =
            (shape.collider).project_point(shape.position, shape.rotation, middle, false);
        let across = Dir3::new(nearest - middle).ok(); // A face of an overlapping shell can lie there.
        let across = across.and_then(|towards| matter(Ray3d::new(middle, towards), 0.0));
        Some(across.map_or(straight, |across| straight.min(across)))
    }

    pub(super) fn shape(&self) -> &Shape {
        &self.body.shape
    }
}

impl Air {
    pub(super) fn shape(&self) -> &Shape {
        &self.shape
    }
}

/// Fixture: blocks, each `size` metres wide, high and deep, its middle at `at`, as one shape.
#[cfg(test)]
fn blocks(blocks: &[(Vec3, Vec3)]) -> Shape {
    let (mut positions, mut indices) = (Vec::new(), Vec::new());
    for &(size, at) in blocks {
        let (corners, triangles) = avian3d::parry::shape::Cuboid::new(size / 2.0).to_trimesh();
        let first = positions.len() as u32;
        positions.extend(corners.into_iter().map(|corner| (corner + at).to_array()));
        indices.extend(triangles.into_iter().flatten().map(|corner| first + corner));
    }
    let part = crate::bake::MeshGeometry {
        positions,
        indices,
        substance: None,
        colliders: default(),
    };
    Shape::at(&part, Vec3::ZERO, Quat::IDENTITY)
}

/// Fixture: one plate of [`blocks`].
#[cfg(test)]
fn slabs(of: &[(Vec3, Vec3)]) -> Plate {
    Plate {
        class: Class::Main,
        node: "Fixture".into(),
        spot: Spot {
            part: "Fixture".into(),
            piece: 0,
        },
        substance: "Fixture".into(),
        name: "Fixture".into(),
        steel: "steel".into(),
        body: Body {
            shape: blocks(of),
            material: VolumeMaterial::fixture(1000.0),
        },
    }
}

/// Fixture: a compartment of one block.
#[cfg(test)]
pub(super) fn room(size: Vec3, at: Vec3) -> Air {
    Air {
        node: "Fixture".into(),
        shape: blocks(&[(size, at)]),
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
        let plates = Plates {
            steel: vec![
                slab(vec3(2.0, 2.0, 0.1), Vec3::ZERO),
                slab(vec3(2.0, 2.0, 0.02), vec3(0.0, 0.0, 0.5)),
                slab(vec3(1.0, 1.0, 0.1), vec3(5.0, 0.0, 0.0)),
            ],
            air: Vec::new(),
        };
        let passed = plates.along(line(vec3(0.3, 0.2, 3.0), vec3(0.3, 0.2, 0.0)), |_| true);
        let order: Vec<usize> = passed.iter().map(|(plate, _)| *plate).collect();
        assert_eq!(order, [1, 0]);
        assert!(passed[0].1.leaves < passed[1].1.enters);
    }

    /// The label's second column: the plates a round has to pass until it is in, whatever air lies between
    /// them and wherever in the last one's steel the compartment ends; so whoever models a compartment
    /// need not meet a plate's inner face. Fixture, met square on and at 60 degrees: a 0.02 m skirt 0.5 m
    /// before a 0.1 m wall, a compartment behind that, and a 0.05 m plate in it. Mutants: the bound taken
    /// for where the line is in, the steel behind it counted, the gap counted, shared steel counted twice, a
    /// hairline between two plates taken for the inside, no steel at all for a line that starts in the tank.
    #[test]
    fn a_line_passes_all_the_steel_before_a_compartment_and_none_in_it() {
        let wide = |deep: f32, at: f32| (vec3(20.0, 20.0, deep), vec3(0.0, 0.0, at));
        let square = line(vec3(0.3, 0.2, 3.0), vec3(0.3, 0.2, 0.0));
        let up = Vec3::Y * 0.1;
        let slant = line(up + vec3(3.0_f32.sqrt(), 0.0, 1.0) * 3.0, up);
        // The wall's faces are at 0.05 and at -0.05.
        for bound in [-0.05_f32, -0.04, 0.04] {
            let (far, wall) = (-1.0, slabs(&[wide(0.1, 0.0)]));
            let mut plates = Plates {
                steel: vec![slabs(&[wide(0.05, -0.5)]), wall, slabs(&[wide(0.02, 0.5)])],
                air: vec![{
                    let (size, at) = wide(bound - far, bound.midpoint(far));
                    room(size, at)
                }],
            };
            let way = |plates: &Plates, line| plates.way(line, &plates.along(line, |_| true));
            let near = |plates: &Plates, line, plain: f32, seen: f32| {
                let way = way(plates, line).expect("the line comes in");
                let off = (way.plain - plain).abs().max((way.seen - seen).abs());
                // The skirt, and the wall with all that lies on it.
                assert!(off < 1e-4 && way.steel.len() == 2, "{bound}: {way:?}");
            };
            near(&plates, square, 0.12, 0.12);
            near(&plates, slant, 0.12, 0.24);
            // A second plate that holds half of the wall's steel.
            plates.steel.push(slabs(&[wide(0.1, 0.05)]));
            near(&plates, square, 0.17, 0.17);
            // One more, a millimetre behind the wall.
            plates.steel.push(slabs(&[wide(0.02, -0.061)]));
            near(&plates, square, 0.19, 0.19);
            near(&plates, slant, 0.19, 0.38);
            let within = line(vec3(0.3, 0.2, -0.2), vec3(0.3, 0.2, -1.0));
            assert_eq!(way(&plates, within), None);
            plates.air.clear();
            assert_eq!(way(&plates, square), None);
        }
    }

    /// A line that clips the edge of a further plate passes no more of it than lies on the line: a player reads
    /// what stands in a round's way, and not the whole of a floor that it grazes. Fixture: a 0.1 m wall, and
    /// behind it a 0.4 m block of whose edge the line passes 0.07 m. Mutant: the block's thickness added.
    #[test]
    fn a_plate_whose_edge_a_line_clips_counts_as_much_as_the_line_passes() {
        let plates = Plates {
            steel: vec![
                slab(vec3(20.0, 20.0, 0.1), Vec3::ZERO),
                slab(vec3(0.4, 0.4, 0.4), vec3(0.0, 0.0, -1.0)),
            ],
            air: vec![room(vec3(20.0, 20.0, 4.0), vec3(0.0, 0.0, -4.0))],
        };
        // Down at 45 degrees, into the block's front 0.05 m over its lower edge and out below.
        let clips = vec3(0.0, -0.15, -0.8);
        let line = line(clips + vec3(0.0, 2.8, 2.8), clips);
        let way = (plates.way(line, &plates.along(line, |_| true))).expect("the line comes in");
        let grazed = 0.05 * 2.0_f32.sqrt();
        assert!((way.plain - (0.1 + grazed)).abs() < 1e-4, "{way:?}");
    }

    /// Every piece of every tank a player can pick reads a thickness from a line drawn at it from
    /// outside, never more than the steel straight in: a plate whose shape a line could not pass would
    /// leave a hole in the armour view. Mutant: a plate built with its faces turned inwards.
    #[test]
    fn every_plate_of_every_tank_can_be_read() {
        for kind in crate::battle_mode::Lineup::of_every_shipped_kind().kinds() {
            let plates = Plates::of(kind);
            for (nth, plate) in plates.steel.iter().enumerate() {
                let widest = |corners: &[Vec3; 3]| {
                    let [a, b, c] = *corners;
                    (b - a).cross(c - a).length()
                };
                let mut faces: Vec<_> = plate.shape().triangles().collect();
                faces.sort_by(|one, other| widest(other).total_cmp(&widest(one)));
                // The widest that lies in no other shell of the plate.
                let met = faces.iter().find_map(|&[a, b, c]| {
                    let outwards = (b - a).cross(c - a).normalize();
                    let on_it = (a + b + c) / 3.0;
                    let line = line(on_it + outwards * 0.001, on_it);
                    let mut passed = plates.along(line, |_| true).into_iter();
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
