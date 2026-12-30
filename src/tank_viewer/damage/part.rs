//! A component of a tank's damage model as it stands (`assets/shaders/tank_part.wesl`): whole in the tint of what
//! it is, with less HP marked, out of action marked otherwise. The game's damage model, game state only.
//!
//! A module or a shell fills with red from below by the share of its HP gone and is charcoal under a red hatch when
//! out of action. A crew member is one tint, paler with less HP and grey when out of action.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use super::{Block, Glass};
use crate::tank_surface::Srgb;
use crate::tank_viewer::look;

/// What is left of a component.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Standing {
    Whole,
    /// The share of its HP gone, above 0 and under 1.
    Reduced(f32),
    Out,
}

impl Standing {
    /// With `gone` of its HP pool gone, 0 to 1, or out of action whatever is left.
    pub(crate) fn of(is_out: bool, gone: f32) -> Self {
        if is_out || gone >= 1.0 {
            Self::Out
        } else if gone > 0.0 {
            Self::Reduced(gone)
        } else {
            Self::Whole
        }
    }

    /// The share of its HP gone, all of it when out of action.
    #[cfg(test)]
    pub(crate) fn fill(self) -> f32 {
        match self {
            Self::Whole => 0.0,
            Self::Reduced(gone) => gone,
            Self::Out => 1.0,
        }
    }
}

/// Where a volume lies in the tank at rest, seen from one of its nodes: over all of them, so that it fills as one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Extent {
    /// The tank's up, in the node's frame.
    up: Vec3,
    /// Its lowest and highest place along that, from the node's own.
    low: f32,
    high: f32,
}

impl Extent {
    /// Of the node at `rest` in the tank, for a volume that lies between two heights of the tank.
    pub(super) fn at(rest: Transform, [low, high]: [f32; 2]) -> Self {
        let node = rest.translation.y;
        Self {
            up: rest.rotation.inverse() * Vec3::Y,
            low: low - node,
            high: high - node,
        }
    }
}

/// Resolution: metres along any axis that no part of a tank reaches, for a level that is under or over all of it.
const BEYOND: f32 = 1.0e4;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct PartLook {
    #[uniform(0)]
    look: Look,
}

/// As `Part` in the shader.
#[derive(ShaderType, Clone, Default)]
struct Look {
    tint: Vec4,
    gone: Vec4,
    line: Vec4,
    level: Vec4,
    hatch: Vec4,
    light: Vec4,
}

impl PartLook {
    /// A whole component of `block`, wherever it is.
    pub(super) fn whole(block: Block) -> Self {
        let look = &look::get().damage;
        let tint = match block {
            Block::Crew => look.crew.0,
            Block::Module => look.module.0,
            Block::Shell => look.shell.0,
            Block::Armour | Block::Gear => unreachable!("armour is glass"),
        };
        Self {
            look: Look {
                tint: linear(tint).extend(Glass::keeps()),
                gone: linear(look.gone.0).extend(0.0),
                line: linear(look.gone_line.0).extend(look.line_px.0.0),
                level: Vec3::Y.extend(-BEYOND),
                hatch: vec4(look.hatch_px.0.0, look.hatch_share.0.0, 0.0, 0.0),
                light: look.light_from.0.0.extend(0.0),
            },
        }
    }

    /// One of `block` that stands so and lies at `extent`.
    pub(super) fn of(block: Block, extent: Extent, standing: Standing) -> Self {
        let mut part = Self::whole(block);
        let (look, of) = (&look::get().damage, &mut part.look);
        match (block, standing) {
            (_, Standing::Whole) => {}
            (Block::Crew, Standing::Reduced(gone)) => {
                let least = look.crew_pale_from.0.0;
                let pale = linear(look.crew_pale.0).extend(of.tint.w);
                of.tint = of.tint.lerp(pale, least + (1.0 - least) * gone);
            }
            (Block::Crew, Standing::Out) => {
                of.tint = linear(look.crew_out.0).extend(of.tint.w);
            }
            (_, Standing::Reduced(gone)) => {
                of.level = extent.up.extend(extent.low.lerp(extent.high, gone));
            }
            (_, Standing::Out) => {
                of.gone = linear(look.out.0).extend(1.0);
                of.line = linear(look.gone.0).extend(of.line.w);
                of.level.w = BEYOND;
            }
        }
        part
    }
}

fn linear(tint: Srgb) -> Vec3 {
    look::colour(tint, 1.0).to_linear().to_vec3()
}

impl Material for PartLook {
    fn fragment_shader() -> ShaderRef {
        "shaders/tank_part.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dark backing of the glass leaves a component's light alone, however it stands: it goes by the alpha. A player
    /// else reads a component behind a plate as darker than one beside it. Mutant: one standing with an alpha of its own.
    #[test]
    fn no_component_is_darkened_with_what_is_behind_the_tank() {
        let extent = Extent::at(Transform::IDENTITY, [0.0, 1.0]);
        for block in [Block::Crew, Block::Module, Block::Shell] {
            for standing in [Standing::Whole, Standing::Reduced(0.5), Standing::Out] {
                let part = PartLook::of(block, extent, standing);
                assert_eq!(part.look.tint.w, Glass::keeps(), "{block:?} {standing:?}");
            }
        }
        assert!(Glass::keeps() < 1.0, "the backing darkens the world");
    }

    /// A component fills over its own height in the tank, whichever way its node is turned and wherever it stands, and all
    /// of its nodes at one height. The player reads from it how much is gone. Mutants: the height taken in the node's
    /// own frame, or of one node alone.
    #[test]
    fn the_level_lies_at_one_height_of_the_tank_on_every_node() {
        // Fixtures: two nodes of one volume, turned and off the ground.
        let nodes = [
            Transform::from_xyz(0.3, 1.2, -2.0).with_rotation(Quat::from_rotation_z(0.8)),
            Transform::from_xyz(-1.0, 0.4, 1.0).with_rotation(Quat::from_rotation_x(-2.1)),
        ];
        let corners = [
            Vec3::ZERO,
            Vec3::new(0.2, 0.5, -0.1),
            Vec3::new(-0.4, 0.1, 0.3),
        ];
        let heights = || {
            let all = nodes
                .iter()
                .flat_map(|node| corners.map(|at| node.transform_point(at).y));
            all.collect::<Vec<_>>()
        };
        let low = heights().into_iter().fold(f32::INFINITY, f32::min);
        let high = heights().into_iter().fold(f32::NEG_INFINITY, f32::max);
        for gone in [0.25, 0.8] {
            for node in nodes {
                let extent = Extent::at(node, [low, high]);
                let part = PartLook::of(Block::Module, extent, Standing::Reduced(gone));
                let level = part.look.level;
                let on_it = node.transform_point(level.xyz() * level.w);
                assert!((on_it.y - low.lerp(high, gone)).abs() < 1e-5, "{on_it}");
            }
        }
    }
}
