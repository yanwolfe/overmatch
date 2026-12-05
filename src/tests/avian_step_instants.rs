//! Tripwires on the instants inside one physics step at which the track's contact pass reads and
//! acts ([`crate::track::contact::configure_instants`]), on the shipped physics composition
//! (`crate::offline_physics`). Game state only. The pass relies on a sleeping body woken inside
//! the step, by a command queued at Read or by one the collision hook queues, being in that step's
//! solver with its resting pair solved; on a force set at `BeltStep` acting in that step alone; and
//! on unordered systems with conflicting access refusing to build the step, so every order the
//! pass needs is stated. Geometry and step counts are fixture data.

use crate::track::contact::{BeltRead, BeltStep};
use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::dynamics::solver::solver_body::{SolverBodies, SolverBodyIndex};
use avian3d::prelude::*;
use bevy::app::PluginGroupBuilder;
use bevy::ecs::schedule::{ScheduleBuildError, ScheduleBuildWarning};
use bevy::ecs::system::{SystemParam, SystemParamItem};
use bevy::prelude::*;

/// Fixture: the side of the resting cube (m).
const SIDE: f32 = 0.4;

/// `physics` mounted as the game mounts it, one physics step per update, with the pass's instants.
fn composed(physics: PluginGroupBuilder) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::transform::TransformPlugin,
        // Avian's collider cache reads `AssetEvent<Mesh>`.
        AssetPlugin::default(),
        physics,
    ))
    .init_asset::<Mesh>();
    crate::track::contact::configure_instants(&mut app);
    crate::headless_test::start_fixed_clock(&mut app);
    crate::headless_test::finish_plugins(&mut app);
    app
}

/// A static slab and a cube resting on it under gravity, stepped until the cube sleeps. Returns
/// `(slab, cube)`.
fn resting_cube(app: &mut App) -> (Entity, Entity) {
    let slab = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            Position(Vec3::NEG_Y * 0.5),
            Collider::cuboid(20.0, 1.0, 20.0),
        ))
        .id();
    let cube = app
        .world_mut()
        .spawn((
            RigidBody::Dynamic,
            Position(Vec3::Y * SIDE / 2.0),
            Collider::cuboid(SIDE, SIDE, SIDE),
        ))
        .id();
    for _ in 0..crate::sim_tick::seconds(10) {
        app.update();
        if app.world().get::<Sleeping>(cube).is_some() {
            return (slab, cube);
        }
    }
    panic!("fixture: the cube must come to rest on the slab");
}

/// The physics steps in which the watched instants were seen, counted from the first watched step.
#[derive(Resource, Default)]
struct Seen {
    step: u32,
    /// The last step whose Read anchor found the sleeper asleep.
    asleep_at_read: Option<u32>,
    /// The first step whose `BeltStep` anchor found the sleeper holding a solver body.
    in_solver: Option<u32>,
    /// The first step whose solver bore the sleeper on its support: a prepared constraint of their
    /// pair naming the sleeper's solver body, with a positive normal impulse.
    solved: Option<u32>,
}

/// Watches `sleeper`, resting on `support`, at the Read anchor, the `BeltStep` anchor and the end
/// of the solver. With `wake_at_read`, the Read anchor removes its `Sleeping` by a command.
fn watch(app: &mut App, support: Entity, sleeper: Entity, wake_at_read: bool) {
    let count = |mut seen: ResMut<Seen>| seen.step += 1;
    let read = move |mut seen: ResMut<Seen>,
                     sleeping: Query<(), With<Sleeping>>,
                     mut commands: Commands| {
        if sleeping.contains(sleeper) {
            seen.asleep_at_read = Some(seen.step);
            if wake_at_read {
                commands.entity(sleeper).remove::<Sleeping>();
            }
        }
    };
    let belt_step = move |mut seen: ResMut<Seen>,
                          awake: Query<&SolverBodyIndex, Without<Sleeping>>,
                          solver: Res<SolverBodies>| {
        let holds = awake.get(sleeper).is_ok_and(|index| {
            index.is_valid() && solver.entities().get(index.0 as usize) == Some(&sleeper)
        });
        if holds && seen.in_solver.is_none() {
            seen.in_solver = Some(seen.step);
        }
    };
    let solved = move |mut seen: ResMut<Seen>,
                       contacts: Res<ContactGraph>,
                       constraints: Res<ConstraintGraph>,
                       indices: Query<&SolverBodyIndex>| {
        let pair = contacts
            .get(support, sleeper)
            .expect("fixture: the sleeper rests on its support")
            .0
            .id;
        let Ok(&index) = indices.get(sleeper) else {
            return; // Out of the solver: nothing of its pair was solved.
        };
        let impulse: f32 = constraints
            .colors
            .iter()
            .flat_map(|color| &color.contact_constraints)
            .filter(|c| c.contact_id == pair && (c.body_index1 == index || c.body_index2 == index))
            .flat_map(|c| &c.points)
            .map(|point| point.normal_part.total_impulse)
            .sum();
        if index.is_valid() && impulse > 0.0 && seen.solved.is_none() {
            seen.solved = Some(seen.step);
        }
    };
    app.init_resource::<Seen>().add_systems(
        PhysicsSchedule,
        (
            count.in_set(PhysicsStepSystems::First),
            read.in_set(BeltRead),
            belt_step.in_set(BeltStep),
            solved
                .after(PhysicsStepSystems::Solver)
                .before(PhysicsStepSystems::Sleeping),
        ),
    );
}

/// The step in which the sleeper was last asleep at the Read anchor, entered the solver and had its
/// pair solved.
fn instants(app: &App) -> [Option<u32>; 3] {
    let seen = app.world().resource::<Seen>();
    [seen.asleep_at_read, seen.in_solver, seen.solved]
}

/// A sleeping body whose `Sleeping` a command queued at the Read anchor removes holds a solver body
/// at the `BeltStep` anchor of the same step, and its resting pair is solved in that step. The
/// track's contact pass relies on it: Read wakes a sleeping support a station bears on, so the
/// support is in the solver of the step that loads it. Mutant: the command applied after
/// `SolverSystems::PrepareSolverBodies`, so the body sits the step out and enters the next.
#[test]
fn a_wake_queued_at_the_read_anchor_lands_in_that_steps_solver() {
    let mut app = composed(crate::offline_physics());
    let (slab, cube) = resting_cube(&mut app);
    watch(&mut app, slab, cube, true);
    app.update();
    let [asleep, in_solver, solved] = instants(&app);
    assert!(asleep.is_some(), "fixture: the cube sleeps into the step");
    assert_eq!(
        in_solver, asleep,
        "the wake puts the cube in its step's solver"
    );
    assert_eq!(
        solved, asleep,
        "the cube's resting pair is solved in that step"
    );
}

/// Wakes every sleeping body of a pair it is asked about and keeps no point of it, so the pair
/// never starts generating constraints: Avian's own status change, which would wake the island in
/// the same window, never fires, and the hook's command is the only wake.
#[derive(SystemParam)]
struct WakingHook<'w, 's> {
    sleeping: Query<'w, 's, (), With<Sleeping>>,
}

impl CollisionHooks for WakingHook<'_, '_> {
    fn modify_contacts(&self, contacts: &mut ContactPair, commands: &mut Commands) -> bool {
        for body in [contacts.body1, contacts.body2].into_iter().flatten() {
            if self.sleeping.contains(body) {
                commands.entity(body).remove::<Sleeping>();
            }
        }
        false
    }
}

/// Keeps no point of a pair it is asked about and queues nothing.
#[derive(SystemParam)]
struct QuietHook;

impl CollisionHooks for QuietHook {
    fn modify_contacts(&self, _: &mut ContactPair, _: &mut Commands) -> bool {
        false
    }
}

/// `crate::offline_physics` with `H` in place of the game's hooks (Avian takes one set), the cube
/// resting on the slab and watched, and a still kinematic sphere sunk into the cube's side, clear
/// of the slab, whose pair `H` is asked about; stepped until the broad phase has paired them.
/// Returns `(app, cube)`.
fn hooked<H: CollisionHooks + 'static>() -> (App, Entity)
where
    for<'w, 's> SystemParamItem<'w, 's, H>: CollisionHooks,
{
    let mut app = composed(
        PhysicsPlugins::default()
            .with_collision_hooks::<H>()
            .build()
            .add(crate::net::physics::extensions),
    );
    let (slab, cube) = resting_cube(&mut app);
    let sphere = app
        .world_mut()
        .spawn((
            RigidBody::Kinematic,
            Position(Vec3::new(SIDE / 2.0 + 0.05, SIDE * 0.75, 0.0)),
            Collider::sphere(0.1),
            ActiveCollisionHooks::MODIFY_CONTACTS,
        ))
        .id();
    watch(&mut app, slab, cube, false);
    // Fixture: enough steps for the broad phase to pair the new sphere with the cube.
    for _ in 0..4 {
        app.update();
    }
    assert!(
        app.world()
            .resource::<ContactGraph>()
            .get(sphere, cube)
            .is_some_and(|(edge, _)| !edge.is_touching()),
        "fixture: the hook keeps no point of the sphere's pair"
    );
    (app, cube)
}

/// A sleeping body whose `Sleeping` a command queued by the collision hook removes holds a solver
/// body at the `BeltStep` anchor of the same step, and its resting pair is solved in that step. The
/// track's contact pass relies on it: the hook wakes a resting tank that a moving body's kept point
/// reaches, and Settle reads late for that tank in the step the hook woke it. The control, a hook
/// that queues nothing, leaves the cube asleep: the wake is the hook's command. Mutant: the hook's
/// commands applied after `SolverSystems::PrepareSolverBodies`.
#[test]
fn a_wake_the_collision_hook_queues_lands_in_that_steps_solver() {
    let (app, _) = hooked::<WakingHook<'static, 'static>>();
    let [asleep, in_solver, solved] = instants(&app);
    assert!(
        asleep.is_some(),
        "fixture: the cube sleeps into a watched step"
    );
    assert_eq!(
        in_solver, asleep,
        "the hook's wake puts the cube in its step's solver"
    );
    assert_eq!(
        solved, asleep,
        "the cube's resting pair is solved in that step"
    );
    let (control, cube) = hooked::<QuietHook>();
    assert!(
        control.world().get::<Sleeping>(cube).is_some() && instants(&control)[1].is_none(),
        "a hook that queues nothing leaves the cube asleep"
    );
}

/// A force set at the `BeltStep` anchor changes the body's velocity by `F·dt/m` in that step, and
/// by nothing in the next. The track's contact pass relies on it: Settle sets every applied ground
/// force of the step there, afresh each step. Mutants: the force set after
/// `SolverSystems::PreSubstep`, past the increments' scaling; the force kept into the next step.
#[test]
fn a_force_set_at_the_belt_step_anchor_acts_in_that_step() {
    let mut app = composed(crate::offline_physics());
    app.insert_resource(Gravity::ZERO);
    let free = app
        .world_mut()
        .spawn((
            RigidBody::Dynamic,
            Position(Vec3::ZERO),
            Collider::cuboid(SIDE, SIDE, SIDE),
        ))
        .id();
    app.update();
    app.update();
    // Fixture: one force, set once.
    let force = Vec3::X * 10.0;
    app.add_systems(
        PhysicsSchedule,
        (move |mut bodies: Query<Forces>, mut set: Local<bool>| {
            if !*set {
                bodies
                    .get_mut(free)
                    .expect("fixture: the free body takes forces")
                    .apply_force(force);
                *set = true;
            }
        })
        .in_set(BeltStep),
    );
    let velocity = |app: &App| app.world().get::<LinearVelocity>(free).unwrap().0;
    let before = velocity(&app);
    app.update();
    let gained = velocity(&app) - before;
    let dt = app
        .world()
        .resource::<Time<Fixed>>()
        .timestep()
        .as_secs_f32();
    let mass = app.world().get::<ComputedMass>(free).unwrap().value();
    let expected = force * dt / mass;
    // Resolution: f32 summation over the substeps.
    assert!(
        (gained - expected).length() <= 1e-4 * expected.length(),
        "the step gained {gained}, the force gives {expected}"
    );
    let held = velocity(&app);
    app.update();
    assert_eq!(velocity(&app), held, "the next step gains nothing");
}

/// Two systems that write one component, unordered, refuse to build the physics step. The track's
/// contact pass relies on it: a pass system that touches what an Avian system at its instant
/// reads or writes is ordered against it, or the game does not start. Mutant: Avian's step built
/// with ambiguity detection at `LogLevel::Warn`.
#[test]
fn unordered_conflicting_systems_refuse_to_build_the_physics_step() {
    let mut app = composed(crate::offline_physics());
    let build = |app: &mut App| {
        app.world_mut()
            .schedule_scope(PhysicsSchedule, |world, schedule| {
                schedule.initialize(world).map(drop)
            })
    };
    build(&mut app).expect("fixture: the shipped physics step builds");
    let writer = |_: Query<&mut LinearVelocity>| {};
    app.add_systems(
        PhysicsSchedule,
        (writer, writer).in_set(PhysicsStepSystems::First),
    );
    assert!(
        matches!(
            build(&mut app),
            Err(ScheduleBuildError::Elevated(
                ScheduleBuildWarning::Ambiguity(_)
            ))
        ),
        "two unordered velocity writers refuse to build"
    );
}
