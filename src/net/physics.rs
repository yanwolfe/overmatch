//! Physics configuration shared by the network client and server.

use avian3d::physics_transform::PhysicsTransformSystems;
use avian3d::prelude::{PhysicsInterpolationPlugin, PhysicsTransformPlugin};
use avian3d::schedule::PhysicsSystems;
use bevy::prelude::*;

/// Own the schedule edges removed with `PhysicsTransformPlugin`: collider propagation runs in
/// Avian's `PhysicsSystems::Prepare` set, BEFORE `TransformToPosition`, as that plugin chains them.
///
/// Everything Avian orders after `TransformToPosition` reads the `ColliderTransform`s propagation
/// writes: `update_collider_scale` (`collision/collider/backend.rs`) and the mass-property sets.
/// Unordered, the collider scale can be taken from a `ColliderTransform` that propagation then
/// overwrites, and stay stale for a tick. A body re-rooted mid-hierarchy (a launched turret) is
/// handed one by Avian's `ColliderOf` hook, decomposed from world matrices an ULP off a unit
/// scale, and the collector refuses armour at any scale but a bit-exact 1 (`ballistics::collect`).
pub(crate) fn plugin(app: &mut App) {
    app.configure_sets(
        FixedPostUpdate,
        (
            PhysicsTransformSystems::Propagate,
            PhysicsTransformSystems::TransformToPosition,
        )
            .chain()
            .in_set(PhysicsSystems::Prepare),
    );
}

/// Shared offline/network policy and the game-owned Avian seams.
/// The narrow-phase settings and the length unit ([`crate::avian_ext::narrow_phase`]) are written
/// here, after Avian's plugins install theirs, before play, and by nothing after: the fork's bounds
/// test before the geometry query relies on every collider's bounds holding the contact tolerance
/// the query runs with.
pub(crate) fn extensions(app: &mut App) {
    app.insert_resource(Time::<Fixed>::from_duration(
        crate::sim_tick::SIM_STEP.timestep,
    ))
    .insert_resource(avian3d::prelude::SubstepCount(
        crate::sim_tick::SIM_STEP.substeps.get(),
    ))
    .add_systems(PreStartup, (certify_step, log_step).chain())
    .add_systems(FixedFirst, certify_step)
    .insert_resource(crate::avian_ext::narrow_phase::config())
    .insert_resource(crate::avian_ext::narrow_phase::length_unit())
    .add_plugins(crate::avian_ext::plugin);
}

/// Refuses a composition whose step is not the owner's: its fixed timestep, exactly its substeps
/// and an unscaled physics clock. The drivetrain's load gate, Driver price and resting trial read
/// the owner's solver interval (`track::transmission`, `check_derived`); these three make it the
/// interval Avian's substep loop runs. It runs before startup and in `FixedFirst`,
/// ahead of both readers of the step in a fixed update: the resting trial in `FixedUpdate`
/// (`track::sim`, `wake_driven_tanks`) and the physics step in `FixedPostUpdate`, inside which the
/// belts' pass and the awake drivetrain run (`track::contact`).
fn certify_step(
    time: Res<Time<Fixed>>,
    substeps: Res<avian3d::prelude::SubstepCount>,
    physics: Res<Time<avian3d::prelude::Physics>>,
) {
    use avian3d::prelude::PhysicsTime;
    let step = crate::sim_tick::SIM_STEP;
    assert_eq!(
        time.timestep(),
        step.timestep,
        "composition Time<Fixed> must equal SIM_STEP.timestep; install the shared physics seam"
    );
    assert_eq!(
        substeps.0,
        step.substeps.get(),
        "composition SubstepCount must equal SIM_STEP.substeps; install the shared physics seam"
    );
    assert!(
        physics.relative_speed_f64() == 1.0,
        "composition Time<Physics> relative speed {} must be 1; scale Time<Virtual> to slow or speed the simulation",
        physics.relative_speed_f64()
    );
}

/// The certified step, once per process, read back from the resources the schedules run, so a
/// run's journal names the step and substeps it ran. No script parses it: hosted pricing takes the
/// timestep from each stats line's `dt_s` (`scripts/aws/drive_price.py`).
fn log_step(time: Res<Time<Fixed>>, substeps: Res<avian3d::prelude::SubstepCount>) {
    info!(
        "sim step: fixed timestep {:.3} ms, {} solver substeps of {:.5} ms",
        time.timestep().as_secs_f64() * 1e3,
        substeps.0,
        time.timestep().as_secs_f64() * 1e3 / f64::from(substeps.0),
    );
}

/// Plugin set required by `LightyearAvianPlugin`: transform sync and interpolation belong to
/// Lightyear, so Avian's own transform and interpolation plugins stay disabled.
pub fn physics_plugins() -> bevy::app::PluginGroupBuilder {
    crate::offline_physics()
        .disable::<PhysicsTransformPlugin>()
        .disable::<PhysicsInterpolationPlugin>()
}

/// Mounts the network physics integration with the game's spawn-transform policy.
pub(crate) fn lightyear_plugin(app: &mut App) {
    use lightyear::avian3d::plugin::{AvianReplicationMode, LightyearAvianPlugin};
    // Avian replication (map §5): mount lightyear_avian3d's ordering fixes, then register the
    // root's Position/Rotation/velocities ourselves. `AvianReplicationMode::Position` replicates the
    // sim pose, never `Transform`; `sync_to_transform: false` keeps physics authority one-way
    // (Position -> Transform in PostUpdate only). Nothing here moves a body by writing its
    // `Transform`: child colliders (servo nodes) reach physics through avian's own
    // `ColliderTransform` propagation from their LOCAL transforms. `register_physics_components`
    // is OFF because the plugin's defaults predict all four components and this client predicts
    // nothing — protocol::plugin owns the registrations.
    app.add_plugins((
        LightyearAvianPlugin {
            replication_mode: AvianReplicationMode::Position {
                sync_to_transform: false,
            },
            register_physics_components: false,
            ..default()
        },
        FramePlacementPlugin,
    ));
    // Position mode installs no per-frame Transform import. This flag lets Avian's spawn hook
    // initialize Transform-only statics at their authored poses instead of at the origin.
    app.world_mut()
        .resource_mut::<avian3d::physics_transform::PhysicsTransformConfig>()
        .transform_to_position = true;
}

/// Replaces Lightyear's Position-mode placement after both networking and physics plugin setup.
pub struct FramePlacementPlugin;

impl Plugin for FramePlacementPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(crate::avian_ext::child_poses::FramePlacementPending);
    }

    fn cleanup(&self, app: &mut App) {
        use bevy::ecs::schedule::ScheduleCleanupPolicy;
        use lightyear::avian3d::plugin::LightyearAvianPlugin;
        let removed = app.remove_systems_in_set(
            RunFixedMainLoop,
            LightyearAvianPlugin::update_child_collider_position,
            ScheduleCleanupPolicy::RemoveSystemsOnly,
        ).expect("Lightyear pose-writer removal requires an initializable RunFixedMainLoop containing its system set");
        assert_eq!(
            removed, 1,
            "the game replaces exactly one Lightyear child placement system"
        );
        app.add_systems(
            RunFixedMainLoop,
            crate::avian_ext::child_poses::place_child_colliders
                .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
        );
        app.world_mut()
            .remove_resource::<crate::avian_ext::child_poses::FramePlacementPending>();
    }
}

#[cfg(test)]
mod tests {
    use avian3d::physics_transform::PhysicsTransformSystems;
    use bevy::ecs::schedule::{NodeId, SystemSet};
    use bevy::prelude::*;

    fn composed() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            super::physics_plugins(),
        ));
        app.init_asset::<Mesh>();
        app.finish();
        app.cleanup();
        app
    }

    /// The drivetrain reads one step; a composition leaving it must refuse before anything in the
    /// fixed update reads the step, at startup and in play, and one composed wrong refuses before
    /// any startup system. A check dropped from `certify_step`, or moved behind a reader, fails
    /// its arm; so does a refusal left to `FixedFirst` alone. The unchanged composition shows the
    /// probes run when nothing refuses.
    #[test]
    fn the_shared_composition_refuses_an_uncertified_step_before_any_fixed_reader() {
        use avian3d::prelude::{Physics, PhysicsTime, SubstepCount};
        use std::sync::{
            Arc,
            atomic::{AtomicU32, Ordering},
        };
        type Change = fn(&mut World);
        let cases: [(Change, Option<&str>); 5] = [
            (
                |world| {
                    let doubled = crate::sim_tick::SIM_STEP.timestep * 2;
                    world.resource_mut::<Time<Fixed>>().set_timestep(doubled);
                },
                Some("composition Time<Fixed>"),
            ),
            (
                |world| {
                    let coarser = crate::sim_tick::SIM_STEP.substeps.get() - 1;
                    world.insert_resource(SubstepCount(coarser));
                },
                Some("composition SubstepCount"),
            ),
            (
                |world| {
                    // Fixture: any scale but one.
                    world
                        .resource_mut::<Time<Physics>>()
                        .set_relative_speed(0.5);
                },
                Some("composition Time<Physics>"),
            ),
            (
                |world| {
                    let finer = crate::sim_tick::SIM_STEP.substeps.get() + 1;
                    world.insert_resource(SubstepCount(finer));
                },
                Some("composition SubstepCount"),
            ),
            (|_| {}, None),
        ];
        for (change, refusal) in cases {
            for after_startup in [false, true] {
                let mut app = composed();
                let read = Arc::new(AtomicU32::new(0));
                let reader = read.clone();
                app.add_systems(FixedPreUpdate, move || {
                    reader.fetch_add(1, Ordering::Relaxed);
                });
                let started = Arc::new(AtomicU32::new(0));
                let starter = started.clone();
                app.add_systems(Startup, move || {
                    starter.fetch_add(1, Ordering::Relaxed);
                });
                if after_startup {
                    app.update();
                }
                change(app.world_mut());
                // Fixture: one fixed update per frame, of the fixed clock's own length.
                let tick = app.world().resource::<Time<Fixed>>().timestep();
                app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(tick));
                let before = read.load(Ordering::Relaxed);
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    app.update();
                    app.update();
                }));
                let Some(refusal) = refusal else {
                    outcome.expect("the shared composition is the owner's step");
                    assert!(read.load(Ordering::Relaxed) > before);
                    assert_eq!(started.load(Ordering::Relaxed), 1);
                    continue;
                };
                let panic = outcome.expect_err("the composition must refuse");
                let message = panic
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| panic.downcast_ref::<&str>().copied())
                    .expect("composition guards panic with a diagnostic");
                assert!(message.contains(refusal), "{message}");
                assert_eq!(
                    read.load(Ordering::Relaxed),
                    before,
                    "the refusal precedes every fixed-update reader"
                );
                assert_eq!(
                    started.load(Ordering::Relaxed),
                    u32::from(after_startup),
                    "a composition built wrong refuses before every startup system"
                );
            }
        }
    }

    /// The resting drivetrain trial (`track::sim`, `wake_driven_tanks`) and the load gate read the
    /// owner's solver interval; awake tanks read Avian's substep clock. One interval for both is
    /// what lets a woken tank replay its trial.
    #[test]
    fn the_substep_clock_advances_by_the_owners_solver_interval() {
        let mut app = composed();
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            crate::sim_tick::SIM_STEP.timestep,
        ));
        app.update();
        app.update();
        assert_eq!(
            app.world()
                .resource::<Time<avian3d::prelude::Substeps>>()
                .delta(),
            crate::sim_tick::SIM_STEP.solver_interval()
        );
    }

    /// A recycled pair bypasses the belt filter and its wake. Every shared physics root must
    /// regenerate candidates so the band the belts' pass read in this step reaches the solver.
    #[test]
    fn shared_physics_keeps_contact_recycling_off() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            super::physics_plugins(),
        ));
        assert_eq!(
            app.world()
                .resource::<avian3d::prelude::NarrowPhaseConfig>()
                .recycle_distance,
            0.0
        );
    }

    /// Collider propagation precedes `TransformToPosition`, as required by [`super::plugin`].
    #[test]
    fn collider_propagation_precedes_transform_to_position() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            super::physics_plugins(),
            super::plugin,
        ));
        let schedules = app.world().resource::<Schedules>();
        let graph = schedules
            .get(FixedPostUpdate)
            .expect("physics runs in FixedPostUpdate")
            .graph();
        let key = |set: PhysicsTransformSystems| {
            graph
                .system_sets
                .get_key(set.intern())
                .unwrap_or_else(|| panic!("{set:?} is configured"))
        };
        assert!(
            graph.dependency().graph().contains_edge(
                NodeId::Set(key(PhysicsTransformSystems::Propagate)),
                NodeId::Set(key(PhysicsTransformSystems::TransformToPosition)),
            ),
            "collider propagation is not ordered before TransformToPosition"
        );
    }
}
