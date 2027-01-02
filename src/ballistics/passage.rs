//! Where a line passes through bodies that stand in no world, by the collector and the walk a round
//! resolves with: overlapping shells are there once, and a gap the walk welds is none.

use avian3d::prelude::{Collider, Position, Rotation, SimpleCollider};
use bevy::prelude::*;

use super::BallisticSurfaces;
use super::collect::{Corridor, Matter, collect_collider};
use super::walk::{
    FaceHit, RayCorridor, VolumeMaterial, VolumeTable, WalkLaws, walk_ray, witness_spans,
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
