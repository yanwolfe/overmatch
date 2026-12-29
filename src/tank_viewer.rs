//! Looking at a tank: its layers there or not, a section through it, what lies inside it, what moves, and
//! what each part of it is.
//!
//! It knows no tank and no screen. Whoever shows a tank puts [`Viewed`] and [`Carried`] on its root beside
//! its `Kind`, lays out [`panel`], [`card`] and [`tip`], writes the player's line of sight to [`Sight`] and
//! tells a click as [`Pick`]. One tank is on view at a time.
//!
//! - What a part is, and which layers it is in, is the tank's own data (`kind::words`).
//! - A closed tank is drawn as its own model has it, and nothing of its inside. With a layer off, a
//!   section in or a hatch open it is opened: the inside ([`inside`]) is drawn too, in place of the model's own
//!   nodes it draws better.
//! - The player lays its turret and gun and has the rest move ([`moving`]). Nothing hides or turns see-through
//!   by itself.

use std::collections::{BTreeSet, HashMap, HashSet};

use bevy::app::SceneSpawnerSystems;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};

use crate::kind::Kind;
use crate::kind::livery::WornPaint;
use crate::kind::words::{Layer, Part, Spot};
use crate::tank::loading::ShellSupply;
use crate::track::link_view::ShoeBelt;

mod card;
mod inside;
mod look;
mod moving;
mod panel;
mod pointing;
mod section;
mod stowage;

pub(crate) use card::{card, cross, fact};
use inside::Insides;
use moving::{Motion, Moved};
pub(crate) use panel::panel;
pub(crate) use pointing::{Beside, Look, Pick, Sight, Sighted, tip};

/// The root of the tank on view, which carries its [`Kind`].
#[derive(Component)]
#[require(WornPaint)]
pub(crate) struct Viewed;

/// The shells aboard the tank on view.
#[derive(Component)]
pub(crate) struct Carried(pub(crate) ShellSupply);

/// On the root once its scene has landed.
#[derive(Component)]
struct Landed;

/// What the player has taken away.
#[derive(Resource, Default)]
struct Opening {
    /// The layers that are not there.
    off: BTreeSet<Layer>,
    section: section::Section,
    /// A hatch is open, or about to be.
    ajar: bool,
}

impl Opening {
    fn shows(&self, part: &Part) -> bool {
        part.layers.iter().any(|layer| !self.off.contains(layer))
    }

    /// Whether the tank's inside can be seen.
    fn is_open(&self) -> bool {
        self.ajar || !self.off.is_empty() || self.section.depth > 0.0
    }

    /// Whether the tank is bared ([`Bared`]).
    fn is_bared(&self) -> bool {
        let outside = [Layer::Armour, Layer::Gear];
        outside.iter().any(|layer| self.off.contains(layer)) || self.section.depth > 0.0
    }
}

/// Which tank is bared: its armour or its running gear is off, or a section is in it. Light then falls where
/// the whole tank lets none.
#[derive(SystemParam)]
pub(crate) struct Bared<'w, 's> {
    viewed: Query<'w, 's, (), With<Viewed>>,
    /// `None` where no viewer is mounted, and so no tank on view.
    opening: Option<Res<'w, Opening>>,
}

impl Bared<'_, '_> {
    pub(crate) fn has(&self, tank: Entity) -> bool {
        self.viewed.contains(tank)
            && (self.opening.as_ref())
                .expect("a tank comes on view where the viewer is mounted")
                .is_bared()
    }
}

/// What the player points at and what lights up as one: a piece of a part, or one shell.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Thing {
    spot: Spot,
    /// The place the shell lies in.
    shell: Option<Entity>,
}

impl From<Spot> for Thing {
    fn from(spot: Spot) -> Self {
        Self { spot, shell: None }
    }
}

/// A drawn mesh of the tank on view.
#[derive(Component)]
struct Drawn {
    /// `None` for a stand-in in the closed hull, which has no words.
    of: Option<Thing>,
    when: When,
}

impl Drawn {
    fn part<'a>(&self, kind: &'a Kind) -> Option<&'a Part> {
        let thing = self.of.as_ref()?;
        Some(kind.words().part(&thing.spot.part))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    Always,
    /// The model's own node, drawn better in the inside.
    Closed,
    /// The inside.
    Opened,
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Opening>()
        .add_plugins((
            inside::plugin,
            moving::plugin,
            panel::plugin,
            card::plugin,
            pointing::plugin,
            section::plugin,
        ))
        .add_observer(turn)
        .add_observer(take_up)
        .add_observer(take_up_belt)
        // A tank set down in `Update` lands here: it is opened in the frame it lands in, and the one it takes
        // the place of has gone.
        .configure_sets(
            SpawnScene,
            inside::Stowed.after(SceneSpawnerSystems::WorldInstanceSpawn),
        )
        .add_systems(
            SpawnScene,
            show.after(Moved)
                .run_if(resource_changed::<Opening>.or_else(any_match_filter::<Added<Drawn>>)),
        );
}

/// Take a layer away, as the player does.
#[cfg(test)]
pub(crate) fn open(world: &mut World) {
    world.resource_mut::<Opening>().off.insert(Layer::Armour);
}

/// The mouse goes on what `mesh` is of; whether that is a thing with words.
#[cfg(test)]
pub(crate) fn point_at(world: &mut World, mesh: Entity) -> bool {
    let thing = (world.get::<Drawn>(mesh)).and_then(|drawn| drawn.of.clone());
    let told = thing.is_some();
    world.insert_resource(pointing::Pointed(thing));
    told
}

/// Put every layer back and the section so deep into the tank on view, 0 to 1.
#[cfg(test)]
pub(crate) fn cut_to(world: &mut World, depth: f32) {
    let mut opening = world.resource_mut::<Opening>();
    opening.off.clear();
    opening.section.depth = depth;
}

/// Turn the turret `traverse` degrees to the left and the gun `elevation` up.
#[cfg(test)]
pub(crate) fn lay(world: &mut World, traverse: f32, elevation: f32) {
    let mut motion = world.resource_mut::<Motion>();
    (motion.traverse, motion.elevation) = (traverse, elevation);
}

/// Where each node a tank of `kind` can have belongs.
fn spots(kind: &Kind) -> HashMap<&str, Spot> {
    (kind.words().pieces(kind.id().year))
        .flat_map(|(spot, nodes)| nodes.iter().map(move |node| (node.as_str(), spot.clone())))
        .collect()
}

/// Another tank than the last on view is whole again and tells nothing; another year of the same keeps what
/// the player took away and the card of a part it has too, to compare.
fn turn(
    add: On<Add<Viewed>>,
    tanks: Query<&Kind>,
    (mut insides, mut opening): (ResMut<Insides>, ResMut<Opening>),
    (mut motion, mut card): (ResMut<Motion>, ResMut<card::Open>),
) {
    let kind = (tanks.get(add.entity)).expect("a tank comes on view with its `Kind`");
    let another = insides.turn_to(kind);
    if another {
        *opening = Opening::default();
        *motion = Motion::default();
    }
    let mut pieces = kind.words().pieces(kind.id().year);
    let has = |part: &String| !another && pieces.any(|(spot, _)| spot.part == *part);
    if !card.part().is_some_and(has) {
        card.set_if_neq(card::Open::default());
    }
}

/// Take up the tank's own drawing as it lands.
fn take_up(
    ready: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    tanks: Query<&Kind, With<Viewed>>,
    drawn: Query<&ChildOf, With<Mesh3d>>,
    names: Query<&Name>,
    insides: Res<Insides>,
    mut commands: Commands,
) {
    let Ok(kind) = tanks.get(ready.entity) else {
        return; // A scene that stands elsewhere.
    };
    let (spots, inside) = (spots(kind), insides.of(kind));
    let apart: HashSet<&str> = kind.sheet().own_material_nodes().collect();
    for entity in scenes.iter_instance_entities(ready.instance_id) {
        let Ok(node) = drawn.get(entity) else {
            continue; // A node.
        };
        let name = names.get(node.parent()).expect("a glb's node has a name");
        if apart.contains(name.as_str()) {
            continue;
        }
        let when = if inside.replaces(name) {
            When::Closed
        } else {
            When::Always
        };
        let of = spots.get(name.as_str()).cloned().map(Thing::from);
        commands.entity(entity).insert(Drawn { of, when });
    }
    commands.entity(ready.entity).insert(Landed);
}

/// A belt is no node of the scene: it is what its first shoe is.
fn take_up_belt(
    add: On<Add<ShoeBelt>>,
    belts: Query<&ChildOf>,
    tanks: Query<&Kind, With<Viewed>>,
    mut commands: Commands,
) {
    let tank = belts.get(add.entity).map(ChildOf::parent);
    let Some(kind) = tank.ok().and_then(|tank| tanks.get(tank).ok()) else {
        return; // A belt of a tank elsewhere.
    };
    let shoe = kind.sheet().track.shoes[0].node.as_str();
    let of = spots(kind).remove(shoe).map(Thing::from);
    let when = When::Always;
    commands.entity(add.entity).insert(Drawn { of, when });
}

fn show(
    opening: Res<Opening>,
    tanks: Query<&Kind, With<Viewed>>,
    mut drawn: Query<(&Drawn, &mut Visibility)>,
) {
    let Some(kind) = tanks.iter().next() else {
        return; // It has just gone, and its meshes with it.
    };
    for (drawn, mut visibility) in &mut drawn {
        let its_time = match drawn.when {
            When::Always => true,
            When::Closed => !opening.is_open(),
            When::Opened => opening.is_open(),
        };
        let there = its_time && (drawn.part(kind)).is_none_or(|part| opening.shows(part));
        visibility.set_if_neq(if there {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tank keeps its shade while its outside is whole: with its crew away it looks from outside as it did.
    /// Mutant: whatever shows the inside bares the tank too.
    #[test]
    fn what_is_off_inside_does_not_bare_a_tank() {
        let without = |layer| Opening {
            off: BTreeSet::from([layer]),
            ..default()
        };
        let crew = without(Layer::Crew);
        assert_eq!((crew.is_open(), crew.is_bared()), (true, false));
        assert!(without(Layer::Armour).is_bared());
        assert!(!Opening::default().is_bared());
    }
}
