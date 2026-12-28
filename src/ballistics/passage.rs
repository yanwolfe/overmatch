//! Where a line passes through one body that stands in no world, by the collector and the walk a round
//! resolves with: overlapping shells are there once, and a gap the walk welds is none.

use avian3d::prelude::{Collider, Position, Rotation};
use bevy::prelude::*;

use super::BallisticSurfaces;
use super::collect::{Corridor, collect_collider};
use super::walk::{RayCorridor, VolumeMaterial, VolumeTable, WalkLaws, walk_ray};

/// A body as a round meets it.
pub(crate) struct Body {
    pub(crate) collider: Collider,
    pub(crate) surfaces: BallisticSurfaces,
    pub(crate) material: VolumeMaterial,
    pub(crate) position: Vec3,
    pub(crate) rotation: Quat,
}

/// A stretch of a line that lies in a body, metres.
pub(crate) struct Passage {
    /// Along the line from its origin to where it goes in and to where it comes out.
    pub(crate) enters: f32,
    pub(crate) leaves: f32,
    /// The matter between them, welded gaps left out.
    pub(crate) matter: f32,
    /// The face it goes in by, outwards.
    pub(crate) face: Dir3,
}

impl Body {
    /// Every passage of `line`, followed `reach` metres to either side of its origin, in order. The body
    /// ends within them.
    pub(crate) fn passages(&self, line: Ray3d, reach: f32) -> Vec<Passage> {
        let laws = WalkLaws::default();
        let (anchor, axis, length) = (line.origin, *line.direction, 2.0 * reach);
        let ahead = Corridor {
            anchor,
            origin: Vec3::ZERO,
            axis,
            length,
            behind: reach,
            seeded: &[],
            handoff: None,
            laws: &laws,
        };
        // No world, so the names are nobody's.
        let volume = Entity::PLACEHOLDER;
        let (surfaces, mut hits) = (Some(&self.surfaces), Vec::new());
        let (position, rotation) = (Position(self.position), Rotation(self.rotation));
        let walked = collect_collider(
            &ahead,
            volume,
            volume,
            &self.collider,
            surfaces,
            position,
            rotation,
            &mut hits,
        )
        .and_then(|_| {
            let corridor = RayCorridor {
                anchor,
                origin: -axis * reach,
                axis,
                length,
                initial_presence: Vec::new(),
                hits,
            };
            walk_ray(
                0,
                &corridor,
                &VolumeTable::new([(volume, self.material)]),
                &laws,
            )
        });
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
}
