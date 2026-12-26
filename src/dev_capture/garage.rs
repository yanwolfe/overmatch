//! The capture's tour of the Garage: at each of the plan's stops ([`super::plan::GarageStop`]) the
//! tank is swapped as an arrow swaps it, kept from the player's file, and the eye stands where the
//! stop says. The stops' and the frames' seconds count from the Garage's opening, which the load and
//! the warm-up put at another second of every run. A stop logs its second on [`Time<Real>`], which
//! `SPIKE_FRAME_COST`'s rows carry, so a swap's cost is read there.

use std::collections::VecDeque;

use bevy::prelude::*;

use super::{Capture, FrameEpoch, WARM_UP, capture, clock, plan};
use crate::battle_mode::Lineup;
use crate::flow::Flow;
use crate::garage::{Eye, Garage};

#[derive(Resource)]
struct Tour {
    /// The stops to come, by time.
    ahead: VecDeque<Stop>,
    /// The app second the Garage opened, once it has.
    opened: Option<f32>,
}

struct Stop {
    at: f32,
    garage: Garage,
    eye: Eye,
}

/// Mounted by the windowed matchmaking client alone, which opens in the Garage. After its
/// [`Lineup`]; inert unless the plan lists `garage` stops.
pub(crate) fn garage_plugin(app: &mut App) {
    let Some(plan) = super::plan().filter(|plan| !plan.garage.is_empty()) else {
        return;
    };
    let lineup = app.world().resource::<Lineup>();
    let tour = (plan.garage.iter().map(|stop| admit(stop, lineup)))
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_else(|error| plan::refuse(plan::PlanError::Field(error)));
    app.insert_resource(Tour {
        ahead: tour.into(),
        opened: None,
    })
    .insert_resource(FrameEpoch(None))
    .add_systems(Update, tour_garage.before(capture).in_set(clock::Cues));
}

fn admit(stop: &plan::GarageStop, lineup: &Lineup) -> Result<Stop, String> {
    let garage = Garage::stated(Some(&stop.tank), lineup)
        .map_err(|error| format!("garage at {} s: {error}", stop.at))?;
    let eye = Eye::at(stop.eye).ok_or_else(|| {
        format!(
            "garage at {} s: eye {:?} is off the room's walk; name a place on it",
            stop.at, stop.eye
        )
    })?;
    Ok(Stop {
        at: stop.at,
        garage,
        eye,
    })
}

fn tour_garage(
    (time, real): (Res<Time>, Res<Time<Real>>),
    flow: Res<State<Flow>>,
    // Absent from a plan that takes no frame.
    frames: Option<Res<Capture>>,
    mut epoch: ResMut<FrameEpoch>,
    mut tour: ResMut<Tour>,
    mut garage: ResMut<Garage>,
    mut eyes: Query<&mut Eye>,
) {
    let now = time.elapsed_secs();
    if tour.opened.is_none() && *flow.get() == Flow::Lobby {
        tour.opened = Some(now);
        epoch.0 = frames.map(|frames| now + frames.at[0] - WARM_UP);
    }
    let Some(opened) = tour.opened else {
        return; // Still loading and warming up.
    };
    while let Some(stop) = tour.ahead.pop_front_if(|stop| stop.at <= now - opened) {
        info!(
            "capture: garage stop at {} s: {} at {:.4} s",
            stop.at,
            stop.garage.tank().id(),
            real.elapsed_secs_f64()
        );
        *garage = stop.garage;
        *eyes
            .single_mut()
            .expect("the Garage opens its one eye at startup") = stop.eye;
    }
}
