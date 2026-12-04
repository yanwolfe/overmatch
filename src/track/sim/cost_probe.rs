//! Brackets for the ignored drivetrain cost observation; absent from normal fixtures and play.
//! They cover the resting tanks' wake, the belts' pass (`super::super::contact`) and every
//! drivetrain system in the physics step.

use super::*;
use crate::track::contact::{close, read};
use std::time::Instant;

#[derive(Resource, Default)]
pub(crate) struct Meter {
    since: Option<Instant>,
    pub(crate) ns: u128,
}

fn start(mut meter: ResMut<Meter>) {
    assert!(meter.since.replace(Instant::now()).is_none());
}

fn end(mut meter: ResMut<Meter>) {
    meter.ns += meter
        .since
        .take()
        .expect("a cost bracket was opened")
        .elapsed()
        .as_nanos();
}

pub(crate) fn install(app: &mut App) {
    use avian3d::prelude::PhysicsStepSystems;
    app.init_resource::<Meter>()
        .add_systems(
            FixedUpdate,
            (
                start.before(wake_driven_tanks),
                end.after(wake_driven_tanks),
            )
                .in_set(SimPhase::DrivingForces),
        )
        .add_systems(
            SubstepSchedule,
            (
                start
                    .after(avian3d::dynamics::integrator::IntegrationSystems::Velocity)
                    .before(prepare_surface_speeds),
                end.after(prepare_surface_speeds)
                    .before(SubstepSolverSystems::WarmStart),
                start
                    .after(SubstepSolverSystems::Relax)
                    .before(collect_surface_speeds),
                end.after(collect_surface_speeds)
                    .before(avian3d::dynamics::solver::xpbd::XpbdSolverSystems::SolveConstraints),
            ),
        )
        .add_systems(
            PhysicsSchedule,
            (
                (start.before(read), end.after(read))
                    .after(PhysicsStepSystems::BroadPhase)
                    .before(PhysicsStepSystems::NarrowPhase),
                (
                    start.after(SolverSystems::PrepareJoints).before(BeltStep),
                    end.after(BeltStep),
                    start.before(open_drivetrains),
                    end.after(open_drivetrains)
                        .before(SolverSystems::PreSubstep),
                )
                    .chain()
                    .in_set(PhysicsStepSystems::Solver),
                (
                    start.before(super::super::contact::stop_contacts::prepare_belt_surfaces),
                    end.after(super::super::contact::stop_contacts::prepare_belt_surfaces),
                )
                    .in_set(SolverSystems::PreSubstep),
                (
                    start.before(commit_drivetrains),
                    end.after(publish_engine_rpm),
                )
                    .in_set(SolverSystems::PostSubstep),
                (start.before(close), end.after(close))
                    .after(PhysicsStepSystems::Solver)
                    .before(PhysicsStepSystems::Sleeping),
            ),
        );
}
