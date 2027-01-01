//! A tank in a battle, or in the picture of a hit, drawn as its damage model, each component as it stands: what [`super`]
//! lays for a tank on view, on the nodes that the tank itself moves. The game's damage model, game state only.
//!
//! Leaving out the tank's own drawing is another's (`crate::sight`, `crate::damage_cam::pen_cam`). The pieces cast no
//! shadow and take none; the tank keeps its own.
//!
//! The tracks of a tank in play are its belts where they run ([`LiveBelts`]); a copy posed as a record says, which has
//! no belts, shows them at rest, as a round meets them. A record is of a place on the tank and not of a shoe: where it
//! met the track it stays, by the hull, and the shoe that was there has run on.

use std::collections::HashMap;
use std::sync::Arc;

use bevy::camera::visibility::NoAutoAabb;
use bevy::ecs::system::SystemParam;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstance;

use super::cut::CutHull;
use super::part::Extent;
use super::{BeltGlass, Block, Glass, Landing, Models, PartLook, Standing, VolumeMesh};
use crate::bake::{NodeGeometry, TankGeometry};
use crate::damage_cam::shapes::HULL_NODE;
use crate::kind::Kind;
use crate::render_policy::{ScopeResolution, VisualScope};
use crate::tank::Tank;
use crate::tank_viewer::section::Faces;
use crate::track::belt_draw::BeltMaterial;

/// On a tank's root: it is drawn as its damage model as long as this is there. Its standings may be replaced; all else
/// is as it was when the pieces were laid.
#[derive(Component, Clone)]
#[component(immutable)]
pub(crate) struct DrawnAsMet {
    /// Every component of its sheet by name, as it stands, and of its places for shells those in which one lies. Of a cut
    /// tank those that are drawn.
    pub(crate) standings: HashMap<String, Standing>,
    /// Who draws it.
    pub(crate) scope: VisualScope,
    /// Of a tank that is cut, its armour and its running gear.
    pub(crate) cut: Option<Arc<CutHull>>,
}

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

/// The belts that tanks in play run on.
#[derive(SystemParam)]
struct LiveBelts<'w, 's> {
    in_play: Query<'w, 's, (), With<Tank>>,
    belts: Query<'w, 's, (Entity, &'static ChildOf, Belt)>,
    /// `None` where no belt is ever drawn, in the armour sandbox.
    worn: Option<Res<'w, Assets<BeltMaterial>>>,
    glasses: Res<'w, Assets<Glass>>,
    belt_glasses: ResMut<'w, Assets<BeltGlass>>,
}

/// What places a belt's shoes: its mesh, its block of the table and the page that lies on.
type Belt = (
    &'static Mesh3d,
    &'static MeshTag,
    &'static MeshMaterial3d<BeltMaterial>,
);

impl LiveBelts<'_, '_> {
    /// The belts of `tank`, none before they hang from it; `None` for a tank that never has any.
    fn of(&self, tank: Entity) -> Option<Vec<Entity>> {
        let runs = self.worn.is_some() && self.in_play.contains(tank);
        let own = (self.belts.iter()).filter(|(_, on, _)| on.parent() == tank);
        runs.then(|| own.map(|(belt, ..)| belt).collect())
    }

    /// Spawn the pieces that draw `belt`, of `matter`, as glass: over its own mesh, so that they run with it. They keep
    /// the level of detail it has now, which on the tank the player drives is the finest at any distance.
    fn draw(
        &mut self,
        commands: &mut Commands,
        models: &Models,
        matter: &str,
        belt: Entity,
        scope: VisualScope,
    ) -> [Entity; 3] {
        let (_, _, (mesh, block, worn)) = self.belts.get(belt).expect("`Self::of` found it");
        let table = (self.worn.as_ref())
            .and_then(|materials| Some(&materials.get(&worn.0)?.extension.table))
            .expect("a belt holds its material");
        let glasses = models.over_belt(&self.glasses, matter, table);
        glasses.map(|glass| {
            let piece = commands.spawn((
                Name::new("Track"),
                mesh.clone(),
                block.clone(),
                // Its mesh's own bounds are those of its shoes unplaced; without any it is always drawn.
                NoAutoAabb,
                MeshMaterial3d(self.belt_glasses.add(glass)),
                Transform::IDENTITY,
                ChildOf(belt),
                scope,
            ));
            piece.id()
        })
    }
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

/// Lay the pieces once the tank is to be drawn so, its own model has landed and its belts hang from it, whichever comes
/// last.
fn lay(
    tanks: Query<(Entity, &Kind, &WorldInstance, &DrawnAsMet), Without<Laid>>,
    landing: Landing,
    mut belts: LiveBelts,
    (models, faces): (Res<Models>, Res<Faces>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (tank, kind, model, met) in &tanks {
        if !landing.has(**model) {
            continue;
        }
        let live = belts.of(tank);
        if live.as_ref().is_some_and(Vec::is_empty) {
            continue;
        }
        let rest = Rest::of(kind);
        let mut laid = Vec::new();
        let mut draw = |volume: VolumeMesh, block: Block, extent: Option<Extent>| {
            let pieces = models.draw(&mut commands, block, &volume, || met.scope);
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
            if block.is_glass() && met.cut.is_some() {
                continue;
            }
            let extent = (!block.is_glass()).then(|| rest.extent(&volume.node, &volume.carrier));
            draw(volume, block, extent);
        }
        if met.cut.is_none() && live.is_none() {
            for track in models.tracks(kind, tank) {
                draw(track, Block::Gear, None);
            }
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
        for belt in live.into_iter().flatten().filter(|_| met.cut.is_none()) {
            let matter = &kind.sheet().track.substance;
            laid.extend(belts.draw(&mut commands, &models, matter, belt, met.scope));
        }
        for kept in met.cut.iter().flat_map(|cut| cut.kept()) {
            let hull = nodes[HULL_NODE];
            let volume = VolumeMesh {
                on: hull,
                carrier: HULL_NODE.to_owned(),
                node: HULL_NODE.to_owned(),
                matter: kept.matter.clone(),
                mesh: Mesh3d(meshes.add(kept.body.clone())),
                place: Transform::IDENTITY,
            };
            laid.extend(models.draw(&mut commands, Block::Armour, &volume, || met.scope));
            if let Some(face) = &kept.face {
                let face = commands.spawn((
                    Name::new("Cut face"),
                    Mesh3d(meshes.add(face.clone())),
                    MeshMaterial3d(faces.of(Some(&kept.matter)).material),
                    ChildOf(hull),
                    met.scope,
                ));
                laid.push(face.id());
            }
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
    for (met, Laid(pieces)) in &tanks {
        // Of the pieces, the glass stands no way.
        let mut parts = parts.iter_many_mut(pieces).matched();
        while let Some((mut part, mut worn, mut visibility)) = parts.fetch_next() {
            let (volume, block) = (&part.volume, part.block);
            let Some(&standing) = met.standings.get(volume) else {
                let may_lack = block == Block::Shell || met.cut.is_some();
                assert!(may_lack, "{volume} is there and stands somehow");
                visibility.set_if_neq(Visibility::Hidden);
                continue;
            };
            // Its node is hidden where the shape is no drawing (`tank::proxy_of`).
            visibility.set_if_neq(Visibility::Visible);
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
