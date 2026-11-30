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
/// Recycling stays off: `OVERMATCH_PATCH.md`, Contact recycling.
/// The narrow-phase settings are written here, before play, and by nothing after: the fork's
/// bounds test before the geometry query relies on every collider's bounds holding the contact
/// tolerance the query runs with.
pub(crate) fn extensions(app: &mut App) {
    app.insert_resource(Time::<Fixed>::from_duration(
        crate::sim_tick::SIM_STEP.timestep,
    ))
    .insert_resource(avian3d::prelude::SubstepCount(
        crate::sim_tick::SIM_STEP.substeps.get(),
    ))
    .add_systems(PreStartup, certify_step)
    .add_systems(FixedPostUpdate, certify_step.before(PhysicsSystems::First))
    .insert_resource(avian3d::prelude::NarrowPhaseConfig {
        recycle_distance: 0.0,
        ..default()
    })
    .add_plugins(crate::avian_ext::plugin);
}

/// Load gates certify the owner's solver interval. Finer subdivisions preserve that
/// certificate; another outer step or a coarser solver invalidates it before simulation.
fn certify_step(
    time: Res<Time<Fixed>>,
    physics: Res<Time<avian3d::prelude::Physics>>,
    substeps: Res<avian3d::prelude::SubstepCount>,
) {
    use avian3d::prelude::PhysicsTime;
    assert_eq!(
        time.timestep(),
        crate::sim_tick::SIM_STEP.timestep,
        "composition Time<Fixed> must equal SIM_STEP.timestep; install the shared physics seam"
    );
    assert_eq!(
        physics.relative_speed_f64(),
        1.0,
        "composition Time<Physics> speed must be unity; use Time<Virtual> for slow motion so SIM_STEP stays the certified interval"
    );
    assert!(
        substeps.0 >= crate::sim_tick::SIM_STEP.substeps.get(),
        "composition SubstepCount must be at least SIM_STEP.substeps; increase solver subdivision before play"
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
        app.insert_resource(Time::<Fixed>::from_duration(
            crate::sim_tick::SIM_STEP.timestep * 2,
        ))
        .insert_resource(avian3d::prelude::SubstepCount(
            crate::sim_tick::SIM_STEP.substeps.get() - 1,
        ));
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

    /// The drivetrain load certificate protects every physics composition, including a
    /// resource changed after startup. Finer integration retains the certificate.
    #[test]
    fn the_shared_composition_refuses_invalid_steps_before_simulating() {
        use crate::sim_tick::SIM_STEP;
        use avian3d::prelude::SubstepCount;
        for after_startup in [false, true] {
            for invalid in 0..3 {
                let mut app = composed();
                if after_startup {
                    app.update();
                }
                if invalid == 1 {
                    app.world_mut()
                        .resource_mut::<Time<Fixed>>()
                        .set_timestep(SIM_STEP.timestep * 2);
                } else if invalid == 0 {
                    app.insert_resource(SubstepCount(SIM_STEP.substeps.get() - 1));
                } else {
                    use avian3d::prelude::PhysicsTime;
                    app.world_mut()
                        .resource_mut::<Time<avian3d::prelude::Physics>>()
                        .set_relative_speed(2.0);
                }
                app.insert_resource(bevy::time::TimeUpdateStrategy::FixedTimesteps(1));
                let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.update()))
                    .expect_err("the composition must refuse before physics");
                let message = panic
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| panic.downcast_ref::<&str>().copied())
                    .expect("composition guards panic with a diagnostic");
                let guard = [
                    "composition SubstepCount",
                    "composition Time<Fixed>",
                    "composition Time<Physics> speed",
                ][invalid];
                assert!(message.contains(guard), "{message}");
            }
        }
        let mut app = composed();
        app.insert_resource(SubstepCount(SIM_STEP.substeps.get() + 1));
        app.insert_resource(bevy::time::TimeUpdateStrategy::FixedTimesteps(1));
        app.update();
        app.update();
    }

    /// A recycled pair bypasses the belt filter and its wake. Every shared physics root must
    /// regenerate candidates so the driving pass's current band reaches the solver.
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
