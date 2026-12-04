//! Tripwires on the instants inside one physics step at which the track's contact pass reads and
//! acts, on the shipped physics composition (`crate::offline_physics`). Game state only. The pass
//! reads between the broad and narrow phases (the Read anchor) and settles after Avian prepares the
//! joints and before it prepares the contact constraints (the `BeltStep` anchor). It relies on a
//! sleeping body woken inside the step, by a command queued at the Read anchor or by one the
//! collision hook queues in the narrow phase, being in that step's solver with its resting pair
//! solved; both wakes land through Bevy's automatic sync points before the narrow phase and before
//! the solver, and Avian's `Sleeping` removal hooks. It relies too on a force set at the `BeltStep`
//! anchor acting in that step. A velocity writer there follows `SolverSystems::PrepareJoints`,
//! whose systems read body velocities: unordered against them the schedule refuses to build.
//! Geometry and step counts are fixture data.

use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::dynamics::solver::schedule::SolverSystems;
use avian3d::dynamics::solver::solver_body::{SolverBodies, SolverBodyIndex};
use avian3d::prelude::*;
use bevy::app::PluginGroupBuilder;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// Fixture: the side of the resting cube (m).
const SIDE: f32 = 0.4;

/// `physics` mounted as the game mounts it, one physics step per update.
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
            read.after(PhysicsStepSystems::BroadPhase)
                .before(PhysicsStepSystems::NarrowPhase),
            belt_step
                .in_set(PhysicsStepSystems::Solver)
                .after(SolverSystems::PrepareJoints)
                .before(SolverSystems::PrepareContactConstraints),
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

/// A sleeping body whose `Sleeping` a command queued by the collision hook removes holds a solver
/// body at the `BeltStep` anchor of the same step, and its resting pair is solved in that step. The
/// track's contact pass relies on it: the hook wakes a resting tank that a moving body's kept point
/// reaches, and Settle reads late for that tank in the step the hook woke it. Mutant: the hook's
/// commands applied after `SolverSystems::PrepareSolverBodies`.
#[test]
fn a_wake_the_collision_hook_queues_lands_in_that_steps_solver() {
    // `crate::offline_physics` with the probe's hook in place of the game's: Avian takes one set.
    let mut app = composed(
        PhysicsPlugins::default()
            .with_collision_hooks::<WakingHook<'static, 'static>>()
            .build()
            .add(crate::net::physics::extensions),
    );
    let (slab, cube) = resting_cube(&mut app);
    // Fixture: a still kinematic sphere sunk into the cube's side, clear of the slab.
    let probe = app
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
    let [asleep, in_solver, solved] = instants(&app);
    assert!(
        asleep.is_some(),
        "fixture: the cube sleeps into a watched step"
    );
    assert!(
        app.world()
            .resource::<ContactGraph>()
            .get(probe, cube)
            .is_some_and(|(edge, _)| !edge.is_touching()),
        "fixture: the hook keeps no point of the pair it wakes the cube through"
    );
    assert_eq!(
        in_solver, asleep,
        "the hook's wake puts the cube in its step's solver"
    );
    assert_eq!(
        solved, asleep,
        "the cube's resting pair is solved in that step"
    );
}

/// A force set at the `BeltStep` anchor changes the body's velocity by `F·dt/m` in that step. The
/// track's contact pass relies on it: Settle sets every applied ground force of the step there.
/// Mutant: the force set after `SolverSystems::PreSubstep`, past the increments' scaling.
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
        .in_set(PhysicsStepSystems::Solver)
        .after(SolverSystems::PrepareJoints)
        .before(SolverSystems::PrepareContactConstraints),
    );
    let before = app.world().get::<LinearVelocity>(free).unwrap().0;
    app.update();
    let gained = app.world().get::<LinearVelocity>(free).unwrap().0 - before;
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
}
