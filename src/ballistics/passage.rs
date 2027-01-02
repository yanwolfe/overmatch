//! Where a line, or a round as wide as it is, passes through bodies that stand in no world, by the collector and the
//! walk a round resolves with: overlapping shells are there once, and a gap the walk welds is none.

use avian3d::prelude::{Collider, Position, Rotation, SimpleCollider};
use bevy::prelude::*;

use super::BallisticSurfaces;
use super::collect::{Corridor, Matter, collect_collider};
use super::resolve::{disc_radius, layout};
use super::walk::{
    DiscCorridor, DiscFrame, FaceHit, RayCorridor, SampleCorridor, VolumeMaterial, VolumeTable,
    WalkLaws, walk_disc, walk_ray, witness_spans,
};
use crate::bake::{MeshGeometry, NodeGeometry};

/// Closed shells ([`crate::bake`]'s manifold gate) at rest in a frame of their own.
pub(crate) struct Shape {
    pub(crate) collider: Collider,
    surfaces: BallisticSurfaces,
    pub(crate) position: Vec3,
    pub(crate) rotation: Quat,
}

/// A body as a round meets it.
pub(crate) struct Body {
    pub(crate) shape: Shape,
    pub(crate) material: VolumeMaterial,
}

/// A stretch of a line that lies in matter, metres.
pub(crate) struct Passage {
    /// Along the line from its origin to where it goes in and to where it comes out.
    pub(crate) enters: f32,
    pub(crate) leaves: f32,
    /// The matter between them, welded gaps left out.
    pub(crate) matter: f32,
    /// The face it goes in by, outwards.
    pub(crate) face: Dir3,
}

impl Shape {
    /// All of `node`, a shape for each of its parts ([`Self::of`]).
    pub(crate) fn all(node: &NodeGeometry) -> impl Iterator<Item = Self> {
        (node.primitives.iter()).map(move |part| Self::of(part, node))
    }

    /// `part` of `node`, in the tank's frame as it stands at rest.
    pub(crate) fn of(part: &MeshGeometry, node: &NodeGeometry) -> Self {
        Self::at(part, node.root_position, node.root_rotation)
    }

    pub(crate) fn at(part: &MeshGeometry, position: Vec3, rotation: Quat) -> Self {
        Self {
            collider: part.trimesh_collider(),
            surfaces: part.surfaces(),
            position,
            rotation,
        }
    }

    pub(crate) fn triangles(&self) -> impl Iterator<Item = [Vec3; 3]> {
        let (at, turned) = (self.position, self.rotation);
        let shape = self.collider.shape_scaled();
        let mesh = shape.as_trimesh().expect("a closed shape is a trimesh");
        (mesh.triangles()).map(move |corners| {
            [corners.a, corners.b, corners.c].map(|corner| at + turned * corner)
        })
    }

    /// The faces `line` meets, followed `reach` metres to either side of its origin, each at its way from
    /// the far end behind and `volume`'s.
    fn faces(&self, line: Ray3d, reach: f32, volume: Entity) -> Vec<FaceHit> {
        let ahead = Corridor {
            anchor: line.origin,
            origin: Vec3::ZERO,
            axis: *line.direction,
            length: 2.0 * reach,
            behind: reach,
            seeded: &[],
            handoff: None,
            laws: &WalkLaws::default(),
        };
        let mut hits = Vec::new();
        collect_collider(
            &ahead,
            volume,
            volume,
            Matter {
                collider: &self.collider,
                surfaces: Some(&self.surfaces),
                bored: default(),
            },
            Position(self.position),
            Rotation(self.rotation),
            &mut hits,
        )
        .unwrap_or_else(|error| error.panic());
        hits
    }

    /// The stretches of `line` inside the shape, in order, each by where it goes in and where it comes out,
    /// metres from its origin. It is followed `reach` metres to either side, and the shape ends within them.
    pub(crate) fn spans(&self, line: Ray3d, reach: f32) -> Vec<(f32, f32)> {
        let along = |t: f64| (t - f64::from(reach)) as f32;
        let hits = self.faces(line, reach, Entity::PLACEHOLDER);
        let met = witness_spans(0, f64::from(2.0 * reach), &hits);
        (met.unwrap_or_else(|error| error.panic()).into_iter())
            .flat_map(|shape| shape.spans)
            .map(|(enters, leaves)| (along(enters), along(leaves)))
            .collect()
    }

    /// Whether `at` is inside.
    pub(crate) fn holds(&self, at: Vec3) -> bool {
        let about = self.collider.aabb(self.position, self.rotation, 0.0);
        if at.cmplt(about.min).any() || at.cmpgt(about.max).any() {
            return false;
        }
        // From inside the box its own diagonal leads out of it, whichever way.
        let up = self.spans(Ray3d::new(at, Dir3::Y), about.size().length());
        up.iter().any(|&(from, to)| from < 0.0 && 0.0 < to)
    }
}

impl Body {
    /// [`passages`] of this one alone.
    pub(crate) fn passages(&self, line: Ray3d, reach: f32) -> Vec<Passage> {
        passages(&[self], line, reach)
    }
}

/// Every passage of `line`, followed `reach` metres to either side of its origin, through `bodies` as a round
/// meets them, in order: matter that two of them share is there once, and two that lie on each other are one
/// passage. The bodies end within that reach.
pub(crate) fn passages(bodies: &[&Body], line: Ray3d, reach: f32) -> Vec<Passage> {
    // No world, so a volume's name is its place among them.
    let named = || (0..).map_while(Entity::from_raw_u32).zip(bodies);
    let axis = *line.direction;
    let corridor = RayCorridor {
        anchor: line.origin,
        origin: -axis * reach,
        axis,
        length: 2.0 * reach,
        initial_presence: Vec::new(),
        hits: named()
            .flat_map(|(volume, body)| body.shape.faces(line, reach, volume))
            .collect(),
    };
    let materials = VolumeTable::new(named().map(|(volume, body)| (volume, body.material)));
    let walked = walk_ray(0, &corridor, &materials, &WalkLaws::default());
    let along = |t: f64| (t - f64::from(reach)) as f32;
    let runs = walked.unwrap_or_else(|error| error.panic()).runs;
    (runs.iter())
        .map(|run| Passage {
            enters: along(run.start),
            leaves: along(run.end),
            matter: run.segments.iter().map(|step| step.material).sum::<f64>() as f32,
            face: Dir3::new(run.entry_normal).expect("a run opens at a face the line met"),
        })
        .collect()
}

/// What a round meets of bodies in one crossing, as the game's plate walk reckons it: lengths are means over the lines of
/// its disc, in metres.
pub(crate) struct Plug {
    /// The matter on its way, welded gaps left out.
    pub(crate) matter: f32,
    /// How thick it is square to its face, where it was met at all: what the law charges it by.
    pub(crate) thick: f32,
    /// The mean of the faces the lines went in by, outwards.
    pub(crate) face: Dir3,
    /// Of every line that met it each stretch, from its own first face on: where that begins and ends, and its matter.
    stretches: Vec<(f32, f32, f32)>,
    /// How many lines the disc has.
    lines: usize,
}

impl Plug {
    /// Its matter deeper in than `depth`.
    pub(crate) fn beyond(&self, depth: f32) -> f32 {
        let of = |&(from, to, matter): &(f32, f32, f32)| {
            matter * (to - from.max(depth)).max(0.0) / (to - from)
        };
        self.stretches.iter().map(of).sum::<f32>() / self.lines as f32
    }
}

/// What a round so `wide` that came to `bodies` at the origin of `line`, its middle's, meets of them, until no line is in
/// any: of bodies `fitted` together, until that is so for more than this. They end within `reach`. `None` where nothing is met
/// there.
pub(crate) fn plug(
    bodies: &[&Body],
    line: Ray3d,
    wide: f32,
    fitted: f32,
    reach: f32,
) -> Option<Plug> {
    /// Resolution, metres: the place is told to a millimetre, which aslant is more along the line.
    const NEAR: f64 = 0.02;
    const TOLD: f64 = 1e-3;
    let named = || (0..).map_while(Entity::from_raw_u32).zip(bodies);
    let axis = *line.direction;
    let frame = DiscFrame::anchored(axis).expect("a direction has a length");
    let sample = |offset: Vec3| SampleCorridor {
        offset,
        initial_presence: Vec::new(),
        hits: named()
            .flat_map(|(volume, body)| {
                let beside = Ray3d::new(line.origin + offset, line.direction);
                body.shape.faces(beside, reach, volume)
            })
            .collect(),
    };
    let radius = disc_radius(wide);
    let corridor = DiscCorridor {
        anchor: line.origin,
        origin: -axis * reach,
        axis,
        length: 2.0 * reach,
        radius,
        frame,
        samples: layout(&frame, radius).into_iter().map(sample).collect(),
    };
    let materials = VolumeTable::new(named().map(|(volume, body)| (volume, body.material)));
    let walked = walk_disc(&corridor, &materials, &WalkLaws::default());
    let walked = walked.unwrap_or_else(|error| error.panic());
    // Pieces that overlap in depth are one crossing (`DiscWalk::first_crossing`).
    let mut crossings: Vec<(f64, f64, Vec<(usize, usize)>)> = Vec::new();
    for piece in &walked.events {
        match crossings.last_mut() {
            Some((_, end, runs)) if piece.start < *end + f64::from(fitted) => {
                *end = end.max(piece.end);
                runs.extend(&piece.runs);
            }
            _ => crossings.push((piece.start, piece.end, piece.runs.clone())),
        }
    }
    let at = f64::from(reach);
    let met = (crossings.into_iter()).find(|&(_, end, _)| end > at + TOLD);
    let (_, _, runs) = met.filter(|&(start, ..)| start < at + NEAR)?;
    let crossing = (walked.crossing_of(runs)).unwrap_or_else(|error| error.panic());
    let mut first = vec![f64::INFINITY; walked.samples()];
    let stretches: Vec<_> = (crossing.runs.iter())
        .map(|&(sample, run)| {
            let run = &walked.walks[sample].runs[run];
            let from = first[sample].min(run.start);
            first[sample] = from;
            let matter = run.segments.iter().map(|step| step.material).sum::<f64>();
            let along = |t: f64| (t - from) as f32;
            (along(run.start), along(run.end), matter as f32)
        })
        .collect();
    Some(Plug {
        matter: stretches.iter().map(|(.., matter)| matter).sum::<f32>() / walked.samples() as f32,
        thick: crossing.normal_thickness(axis) as f32,
        face: Dir3::new(crossing.entry_normal).expect("a crossing opens at faces the lines met"),
        stretches,
        lines: walked.samples(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block from `low` to `high`, each corner moved by `moved`.
    fn block(low: [f32; 3], high: [f32; 3], moved: impl Fn(Vec3) -> Vec3) -> Body {
        let (low, high) = (Vec3::from(low), Vec3::from(high));
        let (corners, triangles) =
            avian3d::parry::shape::Cuboid::new((high - low) / 2.0).to_trimesh();
        let part = MeshGeometry {
            positions: (corners.into_iter())
                .map(|corner| moved(corner + low.midpoint(high)).to_array())
                .collect(),
            indices: triangles.into_iter().flatten().collect(),
            substance: None,
            colliders: default(),
        };
        Body {
            shape: Shape::at(&part, Vec3::ZERO, Quat::IDENTITY),
            material: VolumeMaterial::fixture(1000.0),
        }
    }

    /// WHAT A ROUND MEETS IS COUNTED OVER ITS WIDTH, where it came to it and up to the first gap; or up to a wider one than
    /// between fitted plates, without the air. The player reads from it how near a round came to getting in, and what it
    /// went through. Fixture: a round 0.1 m wide, and plates. Mutants: the middle line alone; its face for the lean of
    /// all, which loses the lines beside a small steep edge; the first crossing of the line; the wall behind the gap; the
    /// gap as matter.
    #[test]
    fn a_plug_is_what_the_whole_round_meets_up_to_a_gap() {
        let slab = |low, high| block(low, high, |corner| corner);
        let met = |bodies: &[&Body], at: f32, along: Vec3, fitted: f32| {
            let line = Ray3d::new(Vec3::X * at, Dir3::new(along).unwrap());
            plug(bodies, line, 0.1, fitted, 10.0)
        };
        let is = |got: f32, wanted: f32| assert!((got - wanted).abs() < 1e-4, "{got}, {wanted}");
        let plate = slab([0.0, -1.0, -1.0], [0.1, 1.0, 1.0]);
        let wall = slab([1.0, -1.0, -1.0], [1.2, 1.0, 1.0]);
        let flat = met(&[&plate, &wall], 0.0, Vec3::X, 0.0).unwrap();
        is(flat.matter, 0.1);
        is(flat.beyond(0.04), 0.06);
        is(
            met(&[&plate, &wall], 1.0, Vec3::X, 0.0).unwrap().matter,
            0.2,
        );
        assert!(met(&[&plate, &wall], 0.5, Vec3::X, 0.0).is_none());

        let lip = slab([0.1, 0.01, -1.0], [0.3, 1.0, 1.0]);
        let some = met(&[&plate, &lip], 0.0, Vec3::X, 0.0).unwrap().matter;
        assert!(0.11 < some && some < 0.29, "{some} m");

        let aslant = Quat::from_rotation_z(std::f32::consts::FRAC_PI_3) * Vec3::X;
        let roof = slab([0.0, -1.0, -1.0], [0.01, 1.0, 1.0]);
        let thin = met(&[&roof], 0.0, aslant, 0.0).unwrap();
        is(thin.matter, 0.02);
        is(thin.thick, 0.01);

        let second = slab([0.11, -1.0, -1.0], [0.16, 1.0, 1.0]);
        is(
            met(&[&plate, &second], 0.0, Vec3::X, 0.0).unwrap().matter,
            0.1,
        );
        is(
            met(&[&plate, &second, &wall], 0.0, Vec3::X, 0.03)
                .unwrap()
                .matter,
            0.15,
        );

        // On the plate, a fifth as high as the round is wide; the face under the round's middle leans by 75 degrees.
        let edge = block([0.0, -0.01, -1.0], [0.05, 0.01, 1.0], |corner| {
            let is_top = corner.x == 0.0 && corner.y > 0.0;
            corner - Vec3::X * if is_top { 0.075 } else { 0.0 }
        });
        let edged = met(&[&plate, &edge], -0.0375, Vec3::X, 0.0).unwrap();
        assert!(
            0.1 < edged.matter && edged.matter < 0.14,
            "{} m",
            edged.matter
        );
        let lean = edged.face.angle_between(Vec3::NEG_X).to_degrees();
        assert!(lean < 20.0, "{lean} degrees");
    }
}
