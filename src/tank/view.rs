use std::collections::HashMap;

use bevy::app::SceneSpawnerSystems;
use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::world_serialization::{
    WorldAsset, WorldAssetRoot, WorldInstanceReady, WorldInstanceSpawner,
};

use super::model::GunBarrel;
use super::servo::{ServoCommand, ServoSpec};
use crate::render_policy::VisualScope;

/// The view glb a root shows the scene of, from the frame the file has landed ([`show_scenes`]).
///
/// A VIEW GLB IS LOADED ONCE. The levels of detail need the whole file, so everyone asks for the
/// file, and for a label of it only once it has landed. Bevy loads the whole file again for a label
/// asked for before that, and the load that lands second replaces every asset of the first: each
/// scene that stands is torn down and spawned again.
#[derive(Component)]
pub(crate) struct ViewGlb(pub(crate) Handle<Gltf>);

/// The scene of the tank view glb `glb`; `None` while the file is loading.
pub(crate) fn view_scene<'a>(
    glb: &Handle<Gltf>,
    gltfs: &'a Assets<Gltf>,
) -> Option<&'a Handle<WorldAsset>> {
    let scene = gltfs.get(glb)?.scenes.first();
    Some(scene.unwrap_or_else(|| {
        panic!(
            "{:?} holds no scene, and `bake` refuses the `.sim.glb` built from it without one",
            glb.path()
        )
    }))
}

/// Spawn the scene of every [`ViewGlb`] that has landed. One that fails to load is refused where it
/// is asked for (`PendingTankAssets::loaded`, `geometry_lod`).
fn show_scenes(
    waiting: Query<(Entity, &ViewGlb), Without<WorldAssetRoot>>,
    gltfs: Res<Assets<Gltf>>,
    mut commands: Commands,
) {
    for (root, glb) in &waiting {
        let Some(scene) = view_scene(&glb.0, &gltfs) else {
            continue; // Still loading.
        };
        commands.entity(root).insert(WorldAssetRoot(scene.clone()));
    }
}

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

/// Join an instantiated GLB view to the already-complete sim skeleton by node name. This hides
/// declared collision proxies, binds declared shadow proxies to the assemblies they stand in for,
/// seeds moving parts from current sim pose, and repairs a turret view whose sim part detached
/// before presentation arrived. It never creates simulation state.
#[expect(
    clippy::too_many_arguments,
    reason = "an observer joining a view to its skeleton: hierarchy, names, transforms and \
              part-role filters"
)]
pub fn bind_tank_view(
    ready: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    blueprint: Option<Res<crate::bake::TankBlueprint>>,
    roots: Query<&SimParts>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    meshes: Query<(), With<Mesh3d>>,
    servos: Query<(), (With<ServoSpec>, With<ServoCommand>)>,
    launched: Query<(), With<crate::damage::LaunchedTurret>>,
    transforms: Query<&Transform>,
    mut commands: Commands,
) {
    let Ok(parts) = roots.get(ready.entity) else {
        return;
    };
    // Which glb nodes must not render: the declared collision and shadow proxies, nothing else.
    // The SHEET decides — never a name suffix. The ballistic plates are the vehicle's rendered body
    // since mesh unification, and enclosed component volumes stay because the closed hull
    // occludes them. A shadow proxy is not hidden here: it is bound as a caster, and its scope
    // keeps it out of every camera instead.
    let geometry = blueprint.as_deref().map(|blueprint| &blueprint.geometry);
    let spec = blueprint.as_deref().map(|blueprint| &*blueprint.spec);
    let shadow_proxy =
        |name: &str| spec.is_some_and(|spec| spec.shadow_proxies.iter().any(|p| p == name));
    let articulated =
        |name: &str| spec.is_some_and(|spec| spec.articulated_nodes().any(|node| node == name));
    let hidden = |name: &str| {
        !shadow_proxy(name) && geometry.is_some_and(|geometry| geometry.is_collision_proxy(name))
    };
    let mut proxy_nodes: Vec<(Entity, bool)> = Vec::new();
    let mut articulated_nodes: Vec<Entity> = Vec::new();
    // The scene that landed and no other entity under the root: the sim skeleton shares its names.
    for entity in scenes.iter_instance_entities(ready.instance_id) {
        let Ok(name) = names.get(entity) else {
            continue;
        };
        let name = name.as_str();
        if hidden(name) {
            commands.entity(entity).insert(Visibility::Hidden);
        }
        // Mesh leaves may share object names but are not part anchors.
        if meshes.contains(entity) {
            continue;
        }
        if shadow_proxy(name) {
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

/// Copy fixed-step barrel recoil into the corresponding view node.
fn sync_view_barrels(
    barrels: Query<(&Transform, &ViewNode), With<GunBarrel>>,
    mut views: Query<&mut Transform, Without<GunBarrel>>,
) {
    for (source, view) in &barrels {
        if let Ok(mut dest) = views.get_mut(view.0) {
            dest.set_if_neq(*source);
        }
    }
}

/// Reparent a launched turret's view subtree under its free simulation body.
///
/// The free body is no longer part of ANY tank, which makes it no longer part of the view subject's
/// body either: it becomes ordinary world geometry, visible from the gunner optic like any other
/// wreckage. Stated here rather than left to `render_policy`'s "no ancestor scope" default, because
/// this is a claim about the turret and not about the absence of a parent.
///
/// The mechanism this replaces walked descendants of a `Tank` and therefore lost track of the
/// subtree the moment it escaped: a turret blown off while the player sat in the optic stayed
/// invisible for the rest of the round.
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

/// Install the view's scene and its attachment, barrel pose synchronization and the tank caster
/// switch.
pub fn view_attach_plugin(app: &mut App) {
    app.add_observer(detach_view_on_turret_launch);
    app.add_systems(
        Update,
        (sync_view_barrels, super::shadow_proxy::switch_tank_casters),
    )
    .add_systems(
        SpawnScene,
        show_scenes
            // No root carries one on the dedicated server, which shows nothing.
            .run_if(any_with_component::<ViewGlb>)
            .before(SceneSpawnerSystems::WorldInstanceSpawn),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render_policy::{self, CameraProfile};

    /// A turret blown off the body the player is riding stops being part of that body.
    ///
    /// The regression this pins is silent and permanent: the mechanism this replaces swept
    /// descendants of a `Tank`, so an escaped subtree froze at whatever it last held. Brew up while
    /// in the gunner optic and the flying turret stayed invisible for the rest of the round —
    /// visible to every other player, and to you from third person, but not from the sight you were
    /// looking through when it happened.
    #[test]
    fn a_launched_turret_leaves_the_view_subject() {
        let mut app = App::new();
        app.add_plugins((render_policy::plugin, view_attach_plugin));
        let world = app.world_mut();
        let optic = world.spawn(CameraProfile::BattlefieldOptic).id();
        let tank = world.spawn(VisualScope::VIEW_SUBJECT_BODY).id();
        let view = world.spawn(ChildOf(tank)).id();
        let armour = world.spawn((Mesh3d(Handle::default()), ChildOf(view))).id();
        let turret = world.spawn((ChildOf(tank), ViewNode(view))).id();
        app.update();
        assert!(
            !render_policy::reaches(app.world(), optic, armour),
            "while attached, the turret is part of the body the optic drops"
        );

        // The launch, exactly as `damage::launch_turrets_on_cookoff` batches it.
        app.world_mut()
            .entity_mut(turret)
            .remove::<ChildOf>()
            .insert(crate::damage::LaunchedTurret);
        app.update();
        assert!(
            render_policy::reaches(app.world(), optic, armour),
            "an escaped turret is world geometry — visible from the sight it was blown off in"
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

        let optic = world.spawn(CameraProfile::BattlefieldOptic).id();
        let tank = world.spawn(VisualScope::VIEW_SUBJECT_BODY).id();
        let hull = world.spawn((Name::new("Hull"), ChildOf(tank))).id();
        // Off its tank, as `damage::launch_turrets_on_cookoff` leaves it.
        let turret = world
            .spawn((Name::new("Turret"), crate::damage::LaunchedTurret))
            .id();
        let parts = [("Hull", hull), ("Turret", turret)];
        let parts = parts.map(|(name, part)| (name.to_owned(), part));
        world
            .entity_mut(tank)
            .insert((SimParts(parts.into()), WorldAssetRoot(scene)))
            .observe(bind_tank_view);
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
            render_policy::reaches(world, optic, under(turret)),
            "the escaped turret is world geometry"
        );
        assert!(
            !render_policy::reaches(world, optic, under(tank)),
            "the hull is still the body the optic drops"
        );
    }
}
