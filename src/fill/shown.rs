//! The crushed rubble a machine that draws the match shows (game state only): KEEP ([`super`]) over
//! the crushes its view has presented, so the drawn ground, the drawn belts, the loose bricks and
//! the free camera meet one surface, the one the authority's belts met at the presented tick. VIEW
//! ONLY: nothing here reaches the simulation, offline neither.
//!
//! The aim ray does not read it: it finds what a round would meet, and rounds pass through rubble
//! still ([`super`]).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::{Crush, Level, Surface};
use crate::terrain_grid::HeightGrid;
use crate::track::terrain::TrackField;

/// The rubble shown now. Changed only where a crush raises it, or a new record clears it.
#[derive(Resource, Default)]
pub(crate) struct ShownFill(pub(crate) Surface);

/// A node the shown surface rose at, and by how much, m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rise {
    pub(crate) node: IVec2,
    pub(crate) by: f32,
}

/// What raises the shown surface.
#[derive(SystemParam)]
pub(crate) struct Raising<'w> {
    shown: ResMut<'w, ShownFill>,
    field: Res<'w, TrackField>,
}

impl Raising<'_> {
    /// Shows the rubble of `crush`, which the authority poured to `level`.
    pub(crate) fn raise(&mut self, crush: &Crush, level: Level) -> Vec<Rise> {
        let field = (self.field.field.as_ref())
            .expect("a world whose record is presented has published its ground");
        (self.shown.0).keep(crush, level, |at| field.height_at(at))
    }

    /// For a new record.
    pub(crate) fn clear(&mut self) {
        self.shown.0 = Surface::default();
    }
}

/// The ground as drawn things lie on it: the terrain, and the shown rubble where it stands higher.
#[derive(Clone, Copy)]
pub(crate) struct ShownGround<'a> {
    pub(crate) terrain: &'a HeightGrid,
    pub(crate) rubble: &'a Surface,
}

impl ShownGround<'_> {
    pub(crate) fn height_at(&self, at: Vec2) -> f32 {
        let rubble = (self.rubble.facet(at)).map_or(f32::NEG_INFINITY, |(height, _)| height);
        self.terrain.height_at(at.x, at.y).max(rubble)
    }

    pub(crate) fn contains(&self, at: Vec2) -> bool {
        self.terrain.contains_xz(at.x, at.y)
    }
}
