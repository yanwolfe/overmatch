//! A tank in a battle drawn as its damage model, each component as it stands: what [`super`] lays for a tank on view, on
//! the nodes that the tank itself moves. The game's damage model, game state only.
//!
//! Leaving out the tank's own drawing is another's (`crate::sight`). The pieces cast no shadow and take none; the tank
//! keeps its own.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::world_serialization::WorldInstance;

use super::part::Extent;
use super::{Block, Landing, Models, PartLook, Standing, VolumeMesh};
use crate::bake::{NodeGeometry, TankGeometry};
use crate::kind::Kind;
use crate::render_policy::{ScopeResolution, VisualScope};

/// On a tank's root: it is drawn as its damage model as long as this is there. Every component of its sheet by name, as
/// it stands, and of its places for shells those in which one lies.
#[derive(Component, Clone, PartialEq, Debug)]
#[component(immutable)]
pub(crate) struct DrawnAsMet(pub(crate) HashMap<String, Standing>);

/// On the same root: what is laid for it.
#[derive(Component)]
struct Laid(Vec<Entity>);

/// On a piece of a component.
#[derive(Component)]
struct Part {
    volume: String,
    block: Block,
    extent: Extent,
    standing: Standing,
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(clear).add_systems(
        PostUpdate,
        (lay, stand)
            .chain()
            .before(ScopeResolution)
            .before(TransformSystems::Propagate),
    );
}

/// Lay the pieces once the tank is to be drawn so and its own model has landed, whichever comes last.
fn lay(
    tanks: Query<(Entity, &Kind, &WorldInstance), (With<DrawnAsMet>, Without<Laid>)>,
    landing: Landing,
    models: Res<Models>,
    mut commands: Commands,
) {
    for (tank, kind, model) in &tanks {
        if !landing.has(**model) {
            continue;
        }
        let rest = Rest::of(kind);
        let mut laid = Vec::new();
        let mut draw = |volume: VolumeMesh, block: Block, extent: Option<Extent>| {
            let scope = || VisualScope::WORLD_EFFECT;
            let pieces = models.draw(&mut commands, block, &volume, scope);
            if let Some(extent) = extent {
                commands.entity(pieces[0]).insert(Part {
                    volume: volume.node,
                    block,
                    extent,
                    standing: Standing::Whole,
                });
            }
            laid.extend(pieces);
        };
        for volume in landing.volumes(**model, kind) {
            let block = Block::of(kind, &volume.node);
            let extent = (!block.is_glass()).then(|| rest.extent(&volume.node, &volume.carrier));
            draw(volume, block, extent);
        }
        let nodes = landing.nodes(**model);
        let (racks, stowed) = (kind.sheet().racks(), kind.body().stowed());
        for (shell, mesh) in stowed.shells().iter().zip(&models.of(kind).shells) {
            let (body, _) = racks.expect("a tank with shells has racks");
            let place = rest.node(&shell.on) * shell.stands;
            let extent = Extent::at(place, span(place, &stowed.mesh(shell).positions));
            let volume = VolumeMesh {
                on: nodes[&*shell.on],
                carrier: shell.on.clone(),
                node: shell.name.clone(),
                matter: body.substance.clone(),
                mesh: Mesh3d(mesh.clone()),
                place: shell.stands,
            };
            draw(volume, Block::Shell, Some(extent));
        }
        commands.entity(tank).insert(Laid(laid));
    }
}

/// Have each component look as it stands.
fn stand(
    tanks: Query<(&DrawnAsMet, &Laid), Or<(Changed<DrawnAsMet>, Added<Laid>)>>,
    mut parts: Query<(&mut Part, &mut MeshMaterial3d<PartLook>, &mut Visibility)>,
    models: Res<Models>,
    mut looks: ResMut<Assets<PartLook>>,
) {
    for (DrawnAsMet(standings), Laid(pieces)) in &tanks {
        // Of the pieces, the glass stands no way.
        let mut parts = parts.iter_many_mut(pieces).matched();
        while let Some((mut part, mut worn, mut visibility)) = parts.fetch_next() {
            let (volume, block) = (&part.volume, part.block);
            let Some(&standing) = standings.get(volume) else {
                assert_eq!(block, Block::Shell, "{volume} is there and stands somehow");
                visibility.set_if_neq(Visibility::Hidden);
                continue;
            };
            visibility.set_if_neq(Visibility::Inherited);
            if part.standing != standing {
                worn.0 = match standing {
                    Standing::Whole => models.whole(block).clone(),
                    _ => looks.add(PartLook::of(block, part.extent, standing)),
                };
                part.standing = standing;
            }
        }
    }
}

/// Take the pieces away with it. Those of a tank that is itself despawned go with their nodes.
fn clear(remove: On<Remove<DrawnAsMet>>, laid: Query<&Laid>, mut commands: Commands) {
    let Ok(Laid(pieces)) = laid.get(remove.entity) else {
        return; // Its model has not landed yet.
    };
    for &piece in pieces {
        commands.entity(piece).try_despawn();
    }
    commands.entity(remove.entity).try_remove::<Laid>();
}

/// A tank at rest, for how high its components lie in it.
struct Rest<'a> {
    geometry: &'a TankGeometry,
    /// Of each component, by its name, over all of its nodes: its lowest and its highest place.
    spans: HashMap<&'a str, [f32; 2]>,
}

impl<'a> Rest<'a> {
    fn of(kind: &'a Kind) -> Self {
        let geometry = kind.body().geometry();
        let mut spans: HashMap<&str, [f32; 2]> = HashMap::new();
        for &node in &geometry.ballistic_volumes {
            let node = &geometry.nodes[node];
            let on = kind.sheet().volume_on(&node.name);
            let (volume, _) = on.expect("a round meets volumes");
            for body in &node.primitives {
                let [low, high] = span(place(node), &body.positions);
                let over = spans.entry(volume).or_insert([low, high]);
                *over = [over[0].min(low), over[1].max(high)];
            }
        }
        Self { geometry, spans }
    }

    fn node(&self, name: &str) -> Transform {
        place(&self.geometry.nodes[self.geometry.by_name[name]])
    }

    /// Of `volume`, seen from its node `on`.
    fn extent(&self, volume: &str, on: &str) -> Extent {
        Extent::at(self.node(on), self.spans[volume])
    }
}

fn place(node: &NodeGeometry) -> Transform {
    Transform::from_translation(node.root_position).with_rotation(node.root_rotation)
}

/// The lowest and the highest of `positions` in the tank, on a node that stands at `rest` in it.
fn span(rest: Transform, positions: &[[f32; 3]]) -> [f32; 2] {
    let heights = positions
        .iter()
        .map(|&at| rest.transform_point(at.into()).y);
    heights.fold([f32::INFINITY, f32::NEG_INFINITY], |[low, high], at| {
        [low.min(at), high.max(at)]
    })
}
