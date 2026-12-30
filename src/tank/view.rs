use std::collections::HashMap;

use bevy::prelude::*;
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};

use super::model::GunBarrel;
use super::servo::{ServoCommand, ServoSpec};
use crate::kind::Kind;
use crate::render_policy::VisualScope;
use crate::shooting::BreechBlock;

/// Name-keyed sim part table used to attach a separately loaded view tree.
#[derive(Component)]
pub struct SimParts(pub HashMap<String, Entity>);

/// View-to-simulation link for a same-named part.
#[derive(Component, Clone, Copy)]
pub struct ViewOf(pub Entity);

/// Simulation-to-view link used by render readers and pose writers.
#[derive(Component, Clone, Copy)]
pub struct ViewNode(pub Entity);

impl ViewNode {
    /// Resolve the view node, falling back to fixed-step sim pose before presentation attaches.
    pub fn resolve(view: Option<&ViewNode>, sim: Entity) -> Entity {
        view.map_or(sim, |view| view.0)
    }
}

/// The view tree has resolved and its declared nodes have been bound to the sim skeleton.
#[derive(Component)]
pub struct TankViewReady;

/// A view node written by servo interpolation; sim-node transforms remain fixed-step truth.
#[derive(Component)]
pub struct ViewServo;

/// What a view node stands in for, where it is not a part to look at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Proxy {
    /// The shape of something no one sees: what the tank collides by, a compartment's air, what a round
    /// meets behind the closed armour.
    Unseen,
    /// A cheap caster of the shadow of the assembly it hangs in.
    Shadow,
}

/// The [`Proxy`] of the view node `name`. The sheet decides, never a name suffix, and nothing else
/// is hidden: the ballistic plates are the vehicle's drawn body. An enclosed component is left out
/// though its armour hides it, for a turret that comes off opens the ring. A node declared both ways
/// is a caster.
pub(crate) fn proxy_of(kind: &Kind, name: &str) -> Option<Proxy> {
    let sheet = kind.sheet();
    let component = (sheet.volume_on(name)).and_then(|(_, volume)| volume.component());
    let is_enclosed = component.is_some_and(|component| {
        let function = component.function;
        component.crew.is_some() || function.is_some_and(|function| function.role.is_enclosed())
    });
    if sheet.shadow_proxies.iter().any(|node| node == name) {
        Some(Proxy::Shadow)
    } else if is_enclosed
        || kind.body().geometry().is_collision_proxy(name)
        || sheet.compartments.contains_key(name)
    {
        Some(Proxy::Unseen)
    } else {
        None
    }
}

/// Join a tank's instantiated GLB view to its already-complete sim skeleton by node name. This
/// hides what no one sees of it, binds declared shadow proxies to the assemblies
/// they stand in for, seeds moving parts from current sim pose, and repairs a turret view whose sim
/// part detached before presentation arrived. It never creates simulation state.
#[expect(
    clippy::too_many_arguments,
    reason = "an observer joining a view to its skeleton: hierarchy, names, transforms and \
              part-role filters"
)]
fn bind_tank_view(
    ready: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    tanks: Query<(&SimParts, &Kind)>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    meshes: Query<(), With<Mesh3d>>,
    servos: Query<(), (With<ServoSpec>, With<ServoCommand>)>,
    launched: Query<(), With<crate::damage::LaunchedTurret>>,
    transforms: Query<&Transform>,
    mut commands: Commands,
) {
    let Ok((parts, kind)) = tanks.get(ready.entity) else {
        return; // A scene that shows no simulated tank.
    };
    let articulated = |name: &str| kind.sheet().articulated_nodes().any(|node| node == name);
    let mut proxy_nodes: Vec<(Entity, bool)> = Vec::new();
    let mut articulated_nodes: Vec<Entity> = Vec::new();
    // The scene that landed and no other entity under the root: the sim skeleton shares its names.
    for entity in scenes.iter_instance_entities(ready.instance_id) {
        let Ok(name) = names.get(entity) else {
            continue;
        };
        let name = name.as_str();
        let proxy = proxy_of(kind, name);
        // A shadow proxy is bound as a caster below, and its scope keeps it out of every camera.
        if proxy == Some(Proxy::Unseen) {
            commands.entity(entity).insert(Visibility::Hidden);
        }
        // Mesh leaves may share object names but are not part anchors.
        if meshes.contains(entity) {
            continue;
        }
        if proxy == Some(Proxy::Shadow) {
            let draws = children
                .iter_descendants(entity)
                .any(|leaf| meshes.contains(leaf));
            proxy_nodes.push((entity, draws));
        }
        if articulated(name) {
            articulated_nodes.push(entity);
        }
        let Some(&sim) = parts.0.get(name) else {
            continue;
        };
        // The launch observer may have fired before this view existed.
        if launched.contains(sim) {
            // Same repair as `detach_view_on_turret_launch`, including the scope: a turret that
            // came off before its presentation arrived is no less escaped.
            commands
                .entity(sim)
                .insert((Visibility::default(), VisualScope::WORLD_SOLID));
            commands
                .entity(entity)
                .insert((ChildOf(sim), Transform::IDENTITY));
            continue;
        }
        commands.entity(entity).insert(ViewOf(sim));
        commands.entity(sim).insert(ViewNode(entity));
        // Avoid flashing authored rest pose when presentation attaches mid-motion.
        if articulated(name)
            && let Ok(&pose) = transforms.get(sim)
        {
            commands.entity(entity).insert(pose);
        }
        if servos.contains(sim) {
            commands.entity(entity).insert(ViewServo);
        }
    }
    let parent = |entity| parents.get(entity).ok().map(ChildOf::parent);
    super::shadow_proxy::plan(ready.entity, &proxy_nodes, &articulated_nodes, parent)
        .bind(&mut commands, ready.entity);
    commands.entity(ready.entity).insert(TankViewReady);
}

/// Copy where each recoiling barrel and each breech block stands into the corresponding view node.
fn sync_view_guns(
    nodes: Query<(&Transform, &ViewNode), Or<(With<GunBarrel>, With<BreechBlock>)>>,
    mut views: Query<&mut Transform, (Without<GunBarrel>, Without<BreechBlock>)>,
) {
    for (source, view) in &nodes {
        if let Ok(mut dest) = views.get_mut(view.0) {
            dest.set_if_neq(*source);
        }
    }
}

/// Reparent a launched turret's view subtree under its free simulation body.
///
/// The free body is no longer part of ANY tank, which makes it no longer part of the view subject's
/// body either: it becomes ordinary world geometry, drawn in every view like any other wreckage.
/// Stated here rather than left to `render_policy`'s "no ancestor scope" default, because this is a
/// claim about the turret and not about the absence of a parent.
///
/// A walk over a `Tank`'s descendants would lose track of the subtree the moment it escaped.
fn detach_view_on_turret_launch(
    add: On<Add<crate::damage::LaunchedTurret>>,
    views: Query<&ViewNode>,
    mut commands: Commands,
) {
    let Ok(view) = views.get(add.entity) else {
        return;
    };
    // The detached sim body becomes a new visibility root — and a new rendering-policy root.
    commands
        .entity(add.entity)
        .insert((Visibility::default(), VisualScope::WORLD_SOLID));
    commands
        .entity(view.0)
        .insert((ChildOf(add.entity), Transform::IDENTITY))
        .remove::<(ViewOf, ViewServo)>();
}

/// Install the view's attachment to its tank, barrel pose synchronization and the tank caster
/// switch.
pub fn view_attach_plugin(app: &mut App) {
    app.add_observer(bind_tank_view)
        .add_observer(detach_view_on_turret_launch)
        .add_systems(
            Update,
            (sync_view_guns, super::shadow_proxy::switch_tank_casters),
        );
}

#[cfg(test)]
mod tests {
    use bevy::world_serialization::{WorldAsset, WorldAssetRoot};

    use super::*;
    use crate::render_policy::{self, CameraProfile};

    /// A turret blown off the body the player is riding stops being part of that body.
    ///
    /// The failure this rules out is silent and permanent: an escaped subtree frozen at what its body
    /// last held. The kill cam's lesson leaves the body out of the view, so the flying turret would
    /// be missing from it, visible to every other player and from any other view of one's own.
    #[test]
    fn a_launched_turret_leaves_the_view_subject() {
        let mut app = App::new();
        app.add_plugins((render_policy::plugin, view_attach_plugin));
        let world = app.world_mut();
        let lesson = world.spawn(CameraProfile::KillCamLesson).id();
        let tank = world.spawn(VisualScope::VIEW_SUBJECT_BODY).id();
        let view = world.spawn(ChildOf(tank)).id();
        let armour = world.spawn((Mesh3d(Handle::default()), ChildOf(view))).id();
        let turret = world.spawn((ChildOf(tank), ViewNode(view))).id();
        app.update();
        assert!(
            !render_policy::reaches(app.world(), lesson, armour),
            "while attached, the turret is part of the body the lesson drops"
        );

        // The launch, exactly as `damage::launch_turrets_on_cookoff` batches it.
        app.world_mut()
            .entity_mut(turret)
            .remove::<ChildOf>()
            .insert(crate::damage::LaunchedTurret);
        app.update();
        assert!(
            render_policy::reaches(app.world(), lesson, armour),
            "an escaped turret is world geometry — visible in the lesson about the hit that blew it off"
        );
    }

    /// A VIEW THAT LANDS AFTER ITS TURRET CAME OFF DRAWS THE TURRET WHERE IT WENT: its turret hangs
    /// from the free body and leaves the view subject, and its hull stays the tank's. Whoever loads
    /// late relies on it. Mutant: a bind without its `launched` arm, which draws the turret on the
    /// hull it left. The subject is the game's damage model.
    #[test]
    fn a_view_that_lands_after_the_launch_follows_the_turret() {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin::default(),
            bevy::world_serialization::WorldSerializationPlugin,
            render_policy::plugin,
            view_attach_plugin,
        ))
        .init_asset::<Mesh>()
        .register_type::<Mesh3d>();

        // The glb's scene: each part a named node with its mesh under it.
        let mut scene = World::new();
        for part in ["Hull", "Turret"] {
            let node = scene.spawn((Name::new(part), Transform::IDENTITY)).id();
            scene.spawn((Mesh3d(Handle::default()), ChildOf(node)));
        }
        let world = app.world_mut();
        let scene = world
            .resource_mut::<Assets<WorldAsset>>()
            .add(WorldAsset::new(scene));

        let lesson = world.spawn(CameraProfile::KillCamLesson).id();
        let tank = world.spawn(VisualScope::VIEW_SUBJECT_BODY).id();
        let hull = world.spawn((Name::new("Hull"), ChildOf(tank))).id();
        // Off its tank, as `damage::launch_turrets_on_cookoff` leaves it.
        let turret = world
            .spawn((Name::new("Turret"), crate::damage::LaunchedTurret))
            .id();
        let parts = [("Hull", hull), ("Turret", turret)];
        let parts = parts.map(|(name, part)| (name.to_owned(), part));
        world.entity_mut(tank).insert((
            crate::kind::fixture().share(),
            SimParts(parts.into()),
            WorldAssetRoot(scene),
        ));
        app.update();
        app.update();

        let world = app.world_mut();
        assert!(world.get::<TankViewReady>(tank).is_some(), "the view bound");
        let mut meshes = world.query_filtered::<Entity, With<Mesh3d>>();
        let meshes: Vec<Entity> = meshes.iter(world).collect();
        let under = |body: Entity| {
            let up = |&node: &Entity| world.get::<ChildOf>(node).map(ChildOf::parent);
            let mut meshes = meshes.iter().copied();
            meshes
                .find(|&mesh| std::iter::successors(Some(mesh), up).any(|node| node == body))
                .expect("each body draws its part")
        };
        assert!(
            render_policy::reaches(world, lesson, under(turret)),
            "the escaped turret is world geometry"
        );
        assert!(
            !render_policy::reaches(world, lesson, under(tank)),
            "the hull is still the body the lesson drops"
        );
    }
}
