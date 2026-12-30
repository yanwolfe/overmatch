//! Where what a track's shoes run on keeps them bright: the raised part of each of their two faces, read off
//! their own meshes as a belt's is built ([`super::belt_draw`]). What it looks like is
//! `assets/shaders/tank_polish.wesl`'s.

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
        let raised = |shoe: &Shoe| -> Vec<f32> {
            let vertices = shoe.vertices.iter();
            vertices.map(|vertex| self.raised(vertex)).collect()
        };
        let whole: Vec<f32> = drawn
            .vertices
            .iter()
            .map(|vertex| vertex.squarely)
            .collect();
        let (authored, mut rubbed) = (raised(&near), raised(&drawn));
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

    /// How rubbed `vertex` is by its place alone.
    fn raised(&self, vertex: &Vertex) -> f32 {
        let under = match vertex.face {
            Face::Ground => self.outer + vertex.place.y,
            Face::Wheels => self.inner - vertex.place.y,
        };
        vertex.squarely * (1.0 - smoothstep(0.0, self.depth, under))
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

    /// A shoe a metre long of flat strips, each `(height, from, to)`: across the shoe at `height` from the
    /// pins, looking away from them.
    fn strips(strips: &[(f32, f32, f32)]) -> Mesh {
        let (mut places, mut normals) = (Vec::new(), Vec::new());
        for &(y, from, to) in strips {
            let corner = |x, z| [x, y, z];
            places.extend([
                corner(from, 0.0),
                corner(to, 0.0),
                corner(from, 1.0),
                corner(from, 1.0),
                corner(to, 0.0),
                corner(to, 1.0),
            ]);
            normals.extend([[0.0, y.signum(), 0.0]; 6]);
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
    /// not at all, changes the belt's tone as a tank drives past its switch. Mutants: a hollow rubbed like a
    /// rib; a rung measured by itself or by another shoe of the list; the wheels' face counted with the
    /// ground's.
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
        let track = TrackShoes::fixture(listed.into());
        let mut cache = BeltMeshes::default();
        for rung in 0..track.rungs() {
            let belt = cache.rung_or_build(shares.len(), rung, Side::Right, &track, &mut assets);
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
                    &[1.0, 0.0, 1.0]
                } else {
                    &[share, 1.0]
                };
                for &wanted in wanted {
                    let is = strips.next().expect("a strip of the belt");
                    assert!((is - wanted).abs() < 1e-4, "rung {rung}: {is} for {wanted}");
                }
            }
        }
    }
}
