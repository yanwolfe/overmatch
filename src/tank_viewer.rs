//! Looking at a tank: as it is drawn, as the armour a round meets or as the game's damage model ([`View`]), its
//! layers there or not, a section through it, what lies inside it, what moves, and what each part of it is.
//!
//! It knows no tank and no screen. Whoever shows a tank puts [`Viewed`] and [`Carried`] on its root beside
//! its `Kind`, lays out [`views`], [`panel`], [`card`] and [`tip`], writes the player's line of sight to
//! [`Sight`], tells a click as [`Pick`] and moves the eye at [`ResetView`]. One tank is on view at a time.
//!
//! - What a part is, and which layers it is in, is the tank's own data (`kind::words`).
//! - A closed tank is drawn as its own model has it, and nothing of its inside. With a layer off, a
//!   section in or a hatch open it is opened: the inside ([`inside`]) is drawn too, in place of the model's own
//!   nodes it draws better.
//! - The player lays its turret and gun and has the rest move ([`moving`]). Nothing hides or turns see-through
//!   by itself.
//!
//! A tank in a battle, or in the picture of a hit, is drawn as its damage model where [`DrawnAsMet`] is on its root
//! ([`damage_model`]), with no viewer mounted.

use std::collections::{BTreeSet, HashMap, HashSet};

use bevy::app::SceneSpawnerSystems;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};

use crate::kind::Kind;
use crate::kind::livery::WornPaint;
use crate::kind::words::{Layer, Part, Spot};
use crate::tank::loading::ShellSupply;
use crate::tank::proxy_of;
use crate::track::link_view::ShoeBelt;

mod armour;
mod card;
mod damage;
mod inside;
mod landing;
mod look;
mod moving;
mod panel;
mod pointing;
mod section;
mod stowage;
mod view;

use armour::Class;
#[cfg(test)]
pub(crate) use armour::Says;
pub(crate) use card::{card, cross, fact};
#[cfg(test)]
pub(crate) use damage::{BeltGlass, Glass, PartLook};
pub(crate) use damage::{Block, DrawnAsMet, Standing, damage_model};
#[cfg(test)]
pub(crate) use inside::read as read_insides;
pub(crate) use inside::{Insides, PaintedPiece, Painting};
pub(crate) use look::{
    BodyShade, HitClock, HitEyes, StrokeLook, StrokeShade, colour, damage_tones, glass_light,
    ground, hit_look, light, line_ink, page_look, quiet_ink, tip_look,
};
use moving::{Motion, Moved};
pub(crate) use panel::panel;
#[cfg(test)]
pub(crate) use pointing::told;
pub(crate) use pointing::{Look, Pick, Sight, Sighted, tip};
pub(crate) use section::{CutPlane, cut_face};
#[cfg(test)]
pub(crate) use section::{put_back, take_off};
pub(crate) use view::{ResetView, Tab, View, pill, tab, views};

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

/// What the player can take away by itself, of each view its own.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Row {
    Layer(Layer),
    Armour(Class),
    Damage(Block),
}

impl Row {
    fn view(self) -> View {
        match self {
            Self::Layer(_) => View::Tank,
            Self::Armour(_) => View::Armour,
            Self::Damage(_) => View::Damage,
        }
    }
}

/// What the player has taken away.
#[derive(Resource, Default)]
struct Opening {
    off: BTreeSet<Row>,
    section: section::Section,
    /// A hatch is open, or about to be.
    ajar: bool,
}

impl Opening {
    fn has(&self, row: Row) -> bool {
        !self.off.contains(&row)
    }

    fn shows(&self, part: &Part) -> bool {
        part.layers.iter().any(|&layer| self.has(Row::Layer(layer)))
    }

    /// Whether the tank's inside can be seen as it is drawn.
    fn is_open(&self) -> bool {
        let bare = self.off.iter().any(|row| row.view() == View::Tank);
        self.ajar || bare || self.section.depth > 0.0
    }

    /// Whether the tank is bared ([`Bared`]).
    fn is_bared(&self) -> bool {
        let outside = [Layer::Armour, Layer::Gear];
        !outside.iter().all(|&layer| self.has(Row::Layer(layer))) || self.section.depth > 0.0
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

/// What the player points at and what lights up as one: a piece of a part, one shell, or one volume of the damage
/// model.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Thing {
    spot: Spot,
    /// The place the shell lies in.
    shell: Option<Entity>,
    /// The component of the sheet, by its node.
    volume: Option<String>,
}

impl From<Spot> for Thing {
    fn from(spot: Spot) -> Self {
        Self {
            spot,
            shell: None,
            volume: None,
        }
    }
}

/// A drawn mesh of the tank on view.
#[derive(Component)]
struct Drawn {
    /// `None` for what the player reads nothing of: a stand-in in the closed hull, and what the damage model view
    /// lets them look through.
    of: Option<Thing>,
    when: When,
}

impl Drawn {
    fn part<'a>(&self, kind: &'a Kind) -> Option<&'a Part> {
        let thing = self.of.as_ref()?;
        Some(kind.words().part(&thing.spot.part))
    }

    /// Whether the player looks through it, and the mouse with them.
    fn is_clear(&self) -> bool {
        matches!(self.when, When::Met(block) if block.is_glass())
    }
}

/// In which view it is drawn, and when there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    /// These three as [`View::Tank`].
    Always,
    /// The model's own node, drawn better in the inside.
    Closed,
    /// The inside.
    Opened,
    /// As [`View::Armour`].
    Bare(Class),
    /// As [`View::Damage`].
    Met(Block),
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Opening>()
        .add_plugins((
            view::plugin,
            armour::plugin,
            damage::plugin,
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
            show.after(Moved).run_if(
                (resource_changed::<Opening>)
                    .or_else(resource_changed::<View>)
                    .or_else(any_match_filter::<Added<Drawn>>),
            ),
        );
}

/// Take a layer away, as the player does.
#[cfg(test)]
pub(crate) fn open(world: &mut World) {
    let armour = Row::Layer(Layer::Armour);
    world.resource_mut::<Opening>().off.insert(armour);
}

/// Whether `mesh` is a piece of the armour view.
#[cfg(test)]
pub(crate) fn is_bare(mesh: EntityRef) -> bool {
    (mesh.get::<Drawn>()).is_some_and(|drawn| matches!(drawn.when, When::Bare(_)))
}

/// Whether `mesh` is a piece of the damage model view.
#[cfg(test)]
pub(crate) fn is_met(mesh: EntityRef) -> bool {
    (mesh.get::<Drawn>()).is_some_and(|drawn| matches!(drawn.when, When::Met(_)))
}

/// The mouse goes on what `mesh` is of; whether that is a thing with words.
#[cfg(test)]
pub(crate) fn point_at(world: &mut World, mesh: Entity) -> bool {
    let is_piece = world.get::<section::Piece>(mesh).is_some();
    let body = world.get::<ChildOf>(mesh).filter(|_| is_piece);
    let body = body.map_or(mesh, ChildOf::parent);
    let thing = (world.get::<Drawn>(body)).and_then(|drawn| drawn.of.clone());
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

/// Of each body that the section has taken something of, what is drawn of it.
#[cfg(test)]
pub(crate) fn cuts(world: &mut World) -> HashMap<Entity, Vec<AssetId<Mesh>>> {
    let mut bodies = world.query::<(Entity, &section::Cut)>();
    let drawn = |&piece: &Entity| world.get::<Mesh3d>(piece).expect("it is drawn").id();
    (bodies.iter(world))
        .map(|(body, cut)| (body, cut.pieces.iter().map(drawn).collect()))
        .collect()
}

/// Open the card of the part of `kind` that `body` is of, if that is armour, of which the section at its end leaves
/// nothing: it goes as far as armour and running gear reach. Whether it is.
#[cfg(test)]
pub(crate) fn open_card(world: &mut World, kind: &Kind, body: Entity) -> bool {
    let drawn = world.get::<Drawn>(body).expect("it is drawn");
    let is_armour = (drawn.part(kind)).is_some_and(|part| part.layers.contains(&Layer::Armour));
    let of = drawn.of.as_ref().filter(|_| is_armour);
    let Some(part) = of.map(|thing| thing.spot.part.clone()) else {
        return false;
    };
    world.insert_resource(card::Open::at(part));
    true
}

#[cfg(test)]
pub(crate) fn has_card(world: &World) -> bool {
    world.resource::<card::Open>().part().is_some()
}

/// Whether the next cut is still being made.
#[cfg(test)]
pub(crate) fn is_cutting(world: &World) -> bool {
    world.resource::<section::Cutting>().is_on()
}

/// Where the section goes through the world.
#[cfg(test)]
pub(crate) fn cut_plane(world: &World) -> Option<impl PartialEq + std::fmt::Debug + use<>> {
    world.resource::<section::Plane>().by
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
        if apart.contains(name.as_str()) || proxy_of(kind, name).is_some() {
            continue; // Nothing a player sees.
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

/// The pieces of the other views show in a tank that is hidden: it draws more than what a player can point at.
fn show(
    (view, opening): (Res<View>, Res<Opening>),
    mut tanks: Query<(&Kind, &mut Visibility), (With<Viewed>, Without<Drawn>)>,
    mut drawn: Query<(&Drawn, &mut Visibility)>,
) {
    let Some((kind, mut tank)) = tanks.iter_mut().next() else {
        return; // It has just gone, and its meshes with it.
    };
    tank.set_if_neq(match *view {
        View::Tank => Visibility::Inherited,
        View::Armour | View::Damage => Visibility::Hidden,
    });
    for (drawn, mut visibility) in &mut drawn {
        let in_layers =
            |its_time: bool| its_time && (drawn.part(kind)).is_none_or(|part| opening.shows(part));
        let in_row = |row: Row| *view == row.view() && opening.has(row);
        let (there, shown) = match drawn.when {
            When::Always => (in_layers(true), Visibility::Inherited),
            When::Closed => (in_layers(!opening.is_open()), Visibility::Inherited),
            When::Opened => (in_layers(opening.is_open()), Visibility::Inherited),
            When::Bare(class) => (in_row(Row::Armour(class)), Visibility::Visible),
            When::Met(block) => (in_row(Row::Damage(block)), Visibility::Visible),
        };
        visibility.set_if_neq(if there { shown } else { Visibility::Hidden });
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
            off: BTreeSet::from([Row::Layer(layer)]),
            ..default()
        };
        let crew = without(Layer::Crew);
        assert_eq!((crew.is_open(), crew.is_bared()), (true, false));
        assert!(without(Layer::Armour).is_bared());
        assert!(!Opening::default().is_bared());
    }
}
