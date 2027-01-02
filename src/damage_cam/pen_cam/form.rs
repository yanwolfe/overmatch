//! Each tank as the picture of a hit draws it: its bodies ([`super::bodies`]) as two meshes, what one sees of it from
//! outside and what stands in it, made once, while the game loads. A vertex names its body, and the stage's table
//! poses and colours bodies ([`super::material`]), so a picture of any shot is the same few draws. What is made for one
//! picture is the faces of its cut, and the inside behind that as it is painted ([`painted`]). The game's damage model,
//! game state only.

use bevy::asset::RenderAssetUsages;
use bevy::math::Affine3A;
use bevy::mesh::{Indices, MeshVertexAttribute, PrimitiveTopology, VertexFormat};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::ComputeTaskPool;

use super::bodies::{self, Body, Part};
use super::material::Pass;
use super::telling::{Cut, Look};
use crate::bake::MeshGeometry;
use crate::battle_mode::Lineup;
use crate::damage_cam::{Stance, shapes};
use crate::kind::{Kind, KindId};
use crate::tank_viewer::{PaintedPiece, Painting};
use crate::track::belt_draw::ATTRIBUTE_RECORD;

/// The way a vertex moves as its body swells, a unit: one way for all that lie in one place, or the body would tear.
pub(super) const ATTRIBUTE_SWELL: MeshVertexAttribute =
    MeshVertexAttribute::new("Swell", 0x0B31_7173, VertexFormat::Float32x3);

/// Resolution: the cosine of the angle under which two faces share their light across an edge, 35 degrees: a wheel is
/// round and a plate has corners.
const FOLD: f32 = 0.819;

/// Resolution: corners nearer than a quarter of a millimetre are one.
const PLACES_PER_M: f32 = 4.0e3;

#[derive(Clone)]
pub(super) struct Form {
    pub(super) outside: Handle<Mesh>,
    pub(super) inside: Handle<Mesh>,
}

/// The form of each tank of the lineup.
#[derive(Resource)]
pub(super) struct Forms {
    of: HashMap<KindId, Form>,
    /// The bodies of the tank that has most.
    pub(super) most: usize,
}

impl Forms {
    pub(super) fn of(&self, kind: &Kind) -> &Form {
        (self.of.get(kind.id())).expect("a record is of a tank of the lineup")
    }

    /// Those of every shipped tank, drawn as nothing.
    #[cfg(test)]
    pub(super) fn blank() -> Self {
        let kinds = crate::kind::shipped_kinds;
        let most = kinds().map(|kind| bodies::of(kind, &default()).len()).max();
        let blank = || Form {
            outside: Handle::default(),
            inside: Handle::default(),
        };
        Self {
            of: kinds().map(|kind| (kind.id().clone(), blank())).collect(),
            most: most.expect("a tank folder ships"),
        }
    }
}

pub(super) fn forge(lineup: Res<Lineup>, mut meshes: ResMut<Assets<Mesh>>, mut commands: Commands) {
    let made = ComputeTaskPool::get().scope(|scope| {
        for kind in lineup.kinds() {
            scope.spawn(async move { (kind.id().clone(), drawn(kind)) });
        }
    });
    let most = made.iter().map(|(_, (bodies, _))| *bodies).max();
    let of = made.into_iter().map(|(id, (_, [outside, inside]))| {
        let form = Form {
            outside: meshes.add(outside),
            inside: meshes.add(inside),
        };
        (id, form)
    });
    commands.insert_resource(Forms {
        of: of.collect(),
        most: most.expect("a lineup fields a tank"),
    });
}

/// How many bodies a tank of `kind` has, and the meshes of its outside and its inside.
fn drawn(kind: &Kind) -> (usize, [Mesh; 2]) {
    let all = bodies::of(kind, &default());
    let (mut outside, mut inside) = (Corners::default(), Corners::default());
    for body in &all {
        let of = if is_outside(body) {
            &mut outside
        } else {
            &mut inside
        };
        of.add(body.mesh, body.number as u32);
    }
    (all.len(), [outside, inside].map(Corners::mesh))
}

/// Whether `body` is in the mesh of its tank's outside.
pub(super) fn is_outside(body: &Body) -> bool {
    body.part.is_hull() || body.part == Part::Dressing
}

/// The faces a cut leaves of a tank, each drawn as the body that [`face_number`] says.
pub(super) fn faces(out: Vec3, faces: &[(Cut, Vec<[Vec3; 3]>)], most: usize) -> Mesh {
    let mut corners = Corners::default();
    for (cut, triangles) in faces {
        for triangle in triangles {
            let ids = triangle.map(|at| corners.push(at, out, out, face_number(*cut, most)));
            corners.triangles.extend(ids);
        }
    }
    corners.mesh()
}

/// The place in the table of the face cut into all that is `cut`: behind those of the tank's own bodies.
pub(super) fn face_number(cut: Cut, most: usize) -> u32 {
    (most + cut as usize) as u32
}

/// The inside of a tank of `kind` that stands so, as `painting` has it, in the record's frame: what lies behind the cut of
/// a picture that draws the tank's `bodies` by `looks`; and by their numbers, whether that has them too. What the hit
/// changed is left to the damage model, and crew that the picture leaves out are not there.
pub(super) fn painted(
    kind: &Kind,
    stance: &Stance,
    painting: &Painting,
    bodies: &[Body],
    looks: &[(Affine3A, Look)],
) -> (Mesh, Vec<bool>) {
    let (words, year) = (kind.words(), kind.id().year);
    let components = bodies.iter().filter_map(|body| {
        let name = body.component.filter(|_| body.part != Part::Shell)?;
        let spot = bodies::spot(kind, body.node)
            .expect("the words of a kind name every volume of its sheet");
        Some((body, name, spot))
    });
    let components: Vec<_> = components.collect();
    let (geometry, stands) = (kind.body().geometry(), shapes::nodes(kind, stance));
    let own = |node: &str| geometry.by_name.get(node).map(|&at| stands[at]);
    let coat = kind.livery().paints()[0].coat.truncate();
    let (mut all, mut is_in) = (Paints::default(), vec![false; bodies.len()]);
    for piece in painting.pieces(own, coat) {
        let Some((spot, _)) = words.piece(year, &piece.node) else {
            continue; // Of another year.
        };
        // A component is a piece of a part, or all of them.
        let of = (components.iter()).filter(|(_, name, of)| *of == spot || *name == spot.part);
        let of: Vec<&Body> = of.map(|(body, ..)| *body).collect();
        let look = |body: &&Body| looks[body.number].1;
        if (of.iter().map(look)).any(|look| matches!(look, Look::Struck { .. } | Look::Gone)) {
            continue;
        }
        for body in &of {
            is_in[body.number] = true;
        }
        all.add(piece, of.iter().any(|body| body.part == Part::Crew));
    }
    (all.mesh(), is_in)
}

#[derive(Default)]
struct Paints {
    places: Vec<Vec3>,
    normals: Vec<Vec3>,
    /// Linear, and 1 on what a cut goes through.
    colours: Vec<Vec4>,
    triangles: Vec<u32>,
}

impl Paints {
    fn add(&mut self, piece: PaintedPiece, is_whole: bool) {
        let first = self.places.len() as u32;
        let is_cut = f32::from(u8::from(!is_whole));
        self.places.extend(piece.places);
        self.normals.extend(piece.normals);
        (self.colours).extend(piece.colours.iter().map(|colour| colour.extend(is_cut)));
        (self.triangles).extend(piece.triangles.iter().map(|corner| first + corner));
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours)
        .with_inserted_indices(Indices::U32(self.triangles))
    }
}

/// What `pass` draws, laid out as all it draws is, for the warm-up.
pub(super) fn specimen(pass: Pass) -> Mesh {
    let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
    if pass == Pass::Painted {
        return Paints {
            places: corners.to_vec(),
            normals: vec![Vec3::Z; 3],
            colours: vec![Vec4::ONE; 3],
            triangles: vec![0, 1, 2],
        }
        .mesh();
    }
    faces(Vec3::Z, &[(Cut::Plain, vec![corners])], 0)
}

#[derive(Default)]
struct Corners {
    places: Vec<Vec3>,
    normals: Vec<Vec3>,
    swells: Vec<Vec3>,
    bodies: Vec<u32>,
    triangles: Vec<u32>,
}

impl Corners {
    fn push(&mut self, place: Vec3, normal: Vec3, swell: Vec3, body: u32) -> u32 {
        self.places.push(place);
        self.normals.push(normal);
        self.swells.push(swell);
        self.bodies.push(body);
        self.places.len() as u32 - 1
    }

    /// `mesh` as body `number`, its faces smooth across an edge under [`FOLD`].
    fn add(&mut self, mesh: &MeshGeometry, number: u32) {
        let positions: Vec<Vec3> = mesh.positions.iter().copied().map(Vec3::from).collect();
        let mut ids = HashMap::<IVec3, usize>::default();
        let places: Vec<usize> = (positions.iter())
            .map(|at| {
                let next = ids.len();
                *ids.entry((at * PLACES_PER_M).round().as_ivec3())
                    .or_insert(next)
            })
            .collect();
        let (triangles, []) = mesh.indices.as_chunks::<3>() else {
            panic!("the bake refuses a body that is not whole triangles");
        };
        let faces: Vec<Vec3> = (triangles.iter())
            .map(|corners| {
                let [a, b, c] = corners.map(|corner| positions[corner as usize]);
                (b - a).cross(c - a)
            })
            .collect();
        // The faces at each place.
        let mut round: Vec<Vec<usize>> = vec![Vec::new(); ids.len()];
        for (face, corners) in triangles.iter().enumerate() {
            for corner in corners {
                let at = &mut round[places[*corner as usize]];
                if at.last() != Some(&face) {
                    at.push(face);
                }
            }
        }
        let swells: Vec<Vec3> = (round.iter())
            .map(|at| {
                at.iter()
                    .map(|&face| faces[face].normalize_or_zero())
                    .sum::<Vec3>()
            })
            .collect();
        let mut made: Vec<Vec<(Vec3, u32)>> = vec![Vec::new(); ids.len()];
        for (corners, &own) in triangles.iter().zip(&faces) {
            for &corner in corners {
                let place = places[corner as usize];
                let is_smooth =
                    |&&face: &&Vec3| face.dot(own) >= FOLD * face.length() * own.length();
                let near = round[place]
                    .iter()
                    .map(|&face| &faces[face])
                    .filter(is_smooth);
                let normal = near.sum::<Vec3>().normalize_or(Vec3::Y);
                let same = (made[place].iter())
                    .find(|(other, _)| other.distance_squared(normal) < 1e-6)
                    .map(|&(_, id)| id);
                let id = same.unwrap_or_else(|| {
                    let swell = swells[place].normalize_or(normal);
                    let id = self.push(positions[corner as usize], normal, swell, number);
                    made[place].push((normal, id));
                    id
                });
                self.triangles.push(id);
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(ATTRIBUTE_SWELL, self.swells)
        .with_inserted_attribute(ATTRIBUTE_RECORD, self.bodies)
        .with_inserted_indices(Indices::U32(self.triangles))
    }
}
