//! Where what a track's shoes run on keeps them bright: what of their own meshes lies near the two faces the
//! model states ([`super::marker_model::DerivedModel`]), worked out as a belt's mesh is built
//! ([`super::belt_draw`]). What it looks like is `assets/shaders/tank_polish.wesl`'s.
//!
//! It is read at vertices, so a rib's edges carry a normal for each face that meets there (marked sharp in the
//! model): across a smooth edge, or down a flank that leans, the rub fades over the whole flank.

use bevy::prelude::*;

use super::belt_draw::Triangles;
use super::link_view::LinkFrame;
use crate::vfx::billboard::smoothstep;

/// The two faces of a track's shoes, m from the line of its pins, and how deep the rubbing goes.
#[derive(Clone, Copy)]
pub(crate) struct Rub {
    /// To the farthest any shoe reaches toward the ground.
    pub(crate) outer: f32,
    /// To the face the wheels run on.
    pub(crate) inner: f32,
    /// How far under either nothing is rubbed any more, m.
    pub(crate) depth: f32,
}

impl Rub {
    /// How rubbed each vertex of `drawn` is, `0..=1`. `drawn` is a rung of the authored shoe `near` and shows
    /// as much rubbed area on each face, so a belt keeps its tone when its rung changes: what has lost its
    /// hollows is rubbed thinner, what has lost its ribs is rubbed evenly over the face it has left.
    pub(super) fn of(&self, near: &Triangles, drawn: &Triangles, frame: &LinkFrame) -> Vec<f32> {
        let [near, drawn] = [near, drawn].map(|shoe| Shoe::of(shoe, frame));
        let whole: Vec<f32> = drawn
            .vertices
            .iter()
            .map(|vertex| vertex.squarely)
            .collect();
        let (authored, mut rubbed) = (self.raised(&near), self.raised(&drawn));
        for face in [Face::Ground, Face::Wheels] {
            let wanted = near.area(face, &authored);
            let has = drawn.area(face, &rubbed);
            let spare = drawn.area(face, &whole) - has;
            for (rubbed, vertex) in rubbed.iter_mut().zip(&drawn.vertices) {
                if vertex.face != face {
                    continue;
                }
                if has > wanted {
                    *rubbed *= wanted / has;
                } else if spare > 0.0 {
                    *rubbed += (vertex.squarely - *rubbed) * ((wanted - has) / spare).min(1.0);
                }
            }
        }
        rubbed
    }

    /// Why the wheels cannot run where [`Self::inner`] says on a track whose authored shoes are `shoes`: a box of
    /// its own states it, where [`Self::outer`] is the shoes' own lowest vertex. A guide horn stands over the
    /// face and is none.
    pub(super) fn check(&self, shoes: &[Triangles], frame: &LinkFrame) -> Result<(), String> {
        let met = |shoe: &Triangles| {
            let shoe = Shoe::of(shoe, frame);
            let there = |vertex: &Vertex| (self.inner - vertex.place.y).abs() < self.depth;
            let share = |vertex: &Vertex| if there(vertex) { vertex.squarely } else { 0.0 };
            let shares: Vec<f32> = shoe.vertices.iter().map(share).collect();
            shoe.area(Face::Wheels, &shares)
        };
        if shoes.iter().map(met).sum::<f32>() > 0.0 {
            return Ok(());
        }
        Err(format!(
            "no face of the track's shoes lies within {} mm of the top of `Link_Box`, which says where the \
             wheels run on them; put its top on that face",
            self.depth * 1000.0
        ))
    }

    /// How rubbed each vertex of `shoe` is by its place alone.
    fn raised(&self, shoe: &Shoe) -> Vec<f32> {
        let raised = |vertex: &Vertex| {
            let under = match vertex.face {
                Face::Ground => self.outer + vertex.place.y,
                Face::Wheels => self.inner - vertex.place.y,
            };
            vertex.squarely * (1.0 - smoothstep(0.0, self.depth, under))
        };
        shoe.vertices.iter().map(raised).collect()
    }
}

/// What a place on a shoe looks toward.
#[derive(Clone, Copy, PartialEq)]
enum Face {
    Ground,
    Wheels,
}

struct Vertex {
    /// In the shoe's canonical frame, y from the line of its pins toward the wheels.
    place: Vec3,
    face: Face,
    /// How squarely it looks that way, `0..=1`.
    squarely: f32,
}

struct Shoe<'a> {
    vertices: Vec<Vertex>,
    corners: &'a [u32],
}

impl<'a> Shoe<'a> {
    fn of(shoe: &'a Triangles, frame: &LinkFrame) -> Self {
        let (turn, _) = frame.correction_and_origin();
        let vertex = |(&place, &normal): (&[f32; 3], &[f32; 3])| {
            let up = (turn * Vec3::from(normal)).y;
            Vertex {
                place: frame.mesh_to_canonical(place.into()),
                face: if up < 0.0 { Face::Ground } else { Face::Wheels },
                squarely: up.abs().min(1.0),
            }
        };
        Self {
            vertices: shoe.places.iter().zip(shoe.normals).map(vertex).collect(),
            corners: &shoe.corners,
        }
    }

    /// `share`, one number a vertex, over all that looks toward `face`, as that sees it, m².
    fn area(&self, face: Face, share: &[f32]) -> f32 {
        let of = |triangle: &[u32; 3]| {
            let corners = triangle.map(|at| at as usize);
            let [a, b, c] = corners.map(|at| self.vertices[at].place);
            let seen = (b - a).cross(c - a).y.abs() / 2.0;
            let looks = (corners.into_iter()).filter(|&at| self.vertices[at].face == face);
            seen * looks.map(|at| share[at]).sum::<f32>() / 3.0
        };
        self.corners.as_chunks::<3>().0.iter().map(of).sum()
    }
}

#[cfg(test)]
impl Rub {
    /// FIXTURE: a plate 5 cm thick, rubbed to 5 mm.
    pub(crate) const FIXTURE: Self = Self {
        outer: 0.03,
        inner: 0.02,
        depth: 0.005,
    };
}

#[cfg(test)]
mod tests {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{PrimitiveTopology, VertexAttributeValues};

    use super::super::belt_draw::BeltMeshes;
    use super::super::link_view::TrackShoes;
    use super::super::side::{PerSide, Side};
    use super::*;

    /// FIXTURE: how high the pins lie in the shoes' mesh, m.
    const PINS: f32 = 0.4;

    /// A shoe a metre long of flat strips, each `(height, from, to)`: across the shoe at `height` from the
    /// pins, looking away from them, and last a flank as high as the first, looking aside.
    fn strips(strips: &[(f32, f32, f32)]) -> Mesh {
        let (mut places, mut normals) = (Vec::new(), Vec::new());
        let flank = (strips[0], [1.0, 0.0, 0.0]);
        let level = strips
            .iter()
            .map(|&strip| (strip, [0.0, strip.0.signum(), 0.0]));
        for ((height, from, to), normal) in level.chain([flank]) {
            let corner = |x, z| [x, PINS + height, z];
            places.extend([
                corner(from, 0.0),
                corner(to, 0.0),
                corner(from, 1.0),
                corner(from, 1.0),
                corner(to, 0.0),
                corner(to, 1.0),
            ]);
            normals.extend([normal; 6]);
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    }

    /// THE GROUND RUBS A SHOE'S RIBS AND NOT ITS HOLLOWS, AND A RUNG WITHOUT THE RIBS SHOWS THEIR SHARE EVENLY.
    /// The player relies on it: rubbed floors read as snow on the tracks, and a far shape that shines whole, or
    /// not at all, changes the belt's tone as a tank drives past its switch. Mutants: a hollow or a flank rubbed
    /// like a rib; a rung measured by itself or by another shoe of the list; the wheels' face counted with the
    /// ground's; heights read from the mesh's origin and not from the pins.
    #[test]
    fn the_ground_rubs_the_ribs_and_a_far_rung_shows_their_share() {
        let Rub {
            outer,
            inner,
            depth,
        } = Rub::FIXTURE;
        let (ribs, hollow) = (-outer, -outer + 1.5 * depth);
        let wheels = (inner, 0.0, 1.0);
        // The share of each shoe that stands out, and its rungs: as authored, its hollows filled, its ribs gone.
        let shares = [0.5, 0.2];
        let mut assets = Assets::<Mesh>::default();
        let listed = shares.map(|share| {
            let rungs = [
                strips(&[(ribs, 0.0, share), (hollow, share, 1.0), wheels]),
                strips(&[(ribs, 0.0, 1.0), wheels]),
                strips(&[(hollow, 0.0, 1.0), wheels]),
            ];
            let rungs = rungs.map(|mesh| PerSide::new(assets.add(mesh.clone()), assets.add(mesh)));
            ("Shoe", rungs.into())
        });
        let pins = [1.0, 0.0].map(|z| Vec3::new(0.0, PINS, z));
        let track = TrackShoes::fixture(listed.into()).pinned(pins);
        let mut cache = BeltMeshes::default();
        for (rung, side) in (0..track.rungs()).flat_map(|rung| Side::ALL.map(|side| (rung, side))) {
            let belt = cache.rung_or_build(shares.len(), rung, side, &track, &mut assets);
            let belt = assets.get(&belt).expect("the cache holds what it built");
            let Some(VertexAttributeValues::Float32x2(read)) = belt.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!("what the fragments read is an f32x2 per vertex");
            };
            let mut strips = read.as_chunks::<6>().0.iter().map(|strip| {
                assert!(
                    strip.iter().all(|of| of == &strip[0]),
                    "a flat strip is even"
                );
                strip[0][1]
            });
            for share in shares {
                let wanted: &[f32] = if rung == 0 {
                    &[1.0, 0.0, 1.0, 0.0]
                } else {
                    &[share, 1.0, 0.0]
                };
                for &wanted in wanted {
                    let is = strips.next().expect("a strip of the belt");
                    assert!(
                        (is - wanted).abs() < 1e-4,
                        "rung {rung} {side:?}: {is} for {wanted}"
                    );
                }
            }
        }
    }

    /// A `Link_Box` THAT STANDS OFF THE FACE THE WHEELS RUN ON IS REFUSED: over it, the face loses its shine and
    /// no picture says why. Mutants: the check left out; a guide horn's top taken for the face.
    #[test]
    fn a_wheels_face_where_the_shoes_have_none_is_refused() {
        let Rub { outer, inner, .. } = Rub::FIXTURE;
        let pins = [1.0, 0.0].map(|z| Vec3::new(0.0, PINS, z));
        let frame = (TrackShoes::fixture(Vec::new()).pinned(pins)).frame(Side::Right);
        let horned = strips(&[
            (-outer, 0.0, 1.0),
            (inner, 0.0, 1.0),
            (inner + 0.1, 0.4, 0.5),
        ]);
        let shoe = [Triangles::of(&horned).expect("a fixture is drawn")];
        let check = |inner| {
            let rub = Rub {
                inner,
                ..Rub::FIXTURE
            };
            rub.check(&shoe, &frame)
        };
        check(inner).expect("the wheels run on the face");
        for off in [-0.006, 0.006] {
            check(inner + off)
                .expect_err("the box's top is 6 mm off the face, past the 5 mm rubbed");
        }
    }
}
