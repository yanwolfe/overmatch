//! How high the fine rubble between the loose bricks stands, in the game's environment destruction (game
//! state only, view only). [`super::heap`] draws it and loose things come down on it ([`Floor`]).
//!
//! THE MOUND IS AS HIGH FOR EVERY PLAYER, whatever the setting Rubble and however much lies elsewhere,
//! for a tank hides behind it: under a bed of bricks the fine rubble stands the look's `bed_m` lower than the
//! surface tracks run on, and where there is no room for that bed it comes up to that surface itself, over
//! the bricks where some lie.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::beds::REVIEW_S;
use super::matter;
use crate::fill::{ShownGround, Surface};
use crate::terrain_grid::HeightGrid;

/// Resolution: how long the fine rubble takes to come up over a bed that goes, s: too slow to be seen to move.
const COVERS_S: f32 = 1.5;

/// What loose things come down on: the fine rubble, or the terrain where that is higher.
#[derive(Clone, Copy)]
pub(super) struct Floor<'a> {
    pub(super) terrain: &'a HeightGrid,
    pub(super) fine: &'a Surface,
}

impl Floor<'_> {
    pub(super) fn height_at(&self, at: Vec2) -> f32 {
        (self.rubble(at)).map_or_else(|| self.terrain(at), |(height, _)| height)
    }

    pub(super) fn terrain(&self, at: Vec2) -> f32 {
        self.terrain.height_at(at.x, at.y)
    }

    /// The height of the fine rubble at `at` and its normal, where it stands over the terrain.
    pub(super) fn rubble(&self, at: Vec2) -> Option<(f32, Vec3)> {
        let (height, rise) = self.fine.sides(at)?;
        (height > self.terrain(at)).then(|| (height, Vec3::new(-rise.x, 1.0, -rise.y).normalize()))
    }

    pub(super) fn contains(&self, at: Vec2) -> bool {
        self.terrain.contains_xz(at.x, at.y)
    }

    /// How high it stands at `at` once all rubble has run out, which then `comes_to` that, over a bed.
    pub(super) fn under_bed(&self, comes_to: ShownGround, at: Vec2) -> f32 {
        let comes = (comes_to.rubble.sides(at)).map_or(f32::NEG_INFINITY, |(height, _)| height);
        (self.height_at(at)).max(comes - matter::look().bed_m)
    }
}

/// The fine rubble, by the nodes of the surface tracks run on.
#[derive(Default)]
pub(super) struct Fine {
    surface: Surface,
    /// The nodes no bed lies over, or not for long, and how far of the way up to that surface it has come there,
    /// 0 to 1.
    bare: HashMap<IVec2, f32>,
    /// Of those, the ones it comes up at with the next frame.
    fills: Vec<IVec2>,
    /// First those at which rubble ran out, so many.
    rose: Vec<IVec2>,
    ran: usize,
}

impl Fine {
    pub(super) fn surface(&self) -> &Surface {
        &self.surface
    }

    pub(super) fn floor<'a>(&'a self, terrain: &'a HeightGrid) -> Floor<'a> {
        Floor {
            terrain,
            fine: &self.surface,
        }
    }

    /// The nodes at which it, or the surface over it, rose in this frame.
    pub(super) fn rose(&self) -> &[IVec2] {
        &self.rose
    }

    /// Of those, the ones at which rubble ran out. A lump that lies where it only comes up in place of a bed
    /// stays as it lies: it is as high for every player.
    pub(super) fn ran(&self) -> &[IVec2] {
        &self.rose[..self.ran]
    }

    /// Nothing has risen yet in this frame.
    pub(super) fn rests(&mut self) {
        self.rose.clear();
        self.ran = 0;
    }

    /// Comes up under `over`, which `rose` at these nodes in this frame.
    pub(super) fn follow(&mut self, over: &Surface, rose: &[IVec2]) {
        self.rose.extend_from_slice(rose);
        self.ran = self.rose.len();
        self.rose.append(&mut self.fills);
        let (look, bare) = (matter::look(), &self.bare);
        // Bare, its highest lumps reach the surface over it.
        let deep = |node: IVec2| {
            let filled = bare.get(&node).copied().unwrap_or(0.0);
            look.bed_m.lerp(look.lumps_m, filled)
        };
        self.surface.follow(over, self.rose.iter().copied(), deep);
    }

    /// It comes up at `node` from now on, where no bed lies, or over the one that does.
    pub(super) fn bare(&mut self, node: IVec2) {
        self.bare.entry(node).or_insert(0.0);
    }

    /// A bed lies over `node`, and over what has come up there.
    pub(super) fn bedded(&mut self, node: IVec2) {
        self.bare.remove(&node);
    }

    pub(super) fn is_bare(&self, node: IVec2) -> bool {
        self.bare.contains_key(&node)
    }

    /// At each review: lets it come up by another step. The nodes at which that was the last.
    pub(super) fn fill(&mut self) -> Vec<IVec2> {
        let mut full = Vec::new();
        for (&node, filled) in self.bare.iter_mut().filter(|(_, filled)| **filled < 1.0) {
            *filled = (*filled + REVIEW_S / COVERS_S).min(1.0);
            self.fills.push(node);
            if *filled == 1.0 {
                full.push(node);
            }
        }
        full
    }
}
