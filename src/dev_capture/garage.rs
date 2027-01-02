//! The capture's tour of the Garage: at each of the plan's stops ([`super::plan::GarageStop`]) the
//! tank is picked as an arrow picks it, and the eye stands where the stop says. The picks are kept
//! beside the frames, never in the player's file, and written when a player's are, once the Garage
//! has rested; a plan that takes no frame keeps none. Every run starts as a new player's: what an
//! earlier one kept there goes first. The stops' and the frames' seconds count from
//! the Garage's opening, which the load and the warm-up put at another second of every run. A stop
//! logs its second on [`Time<Real>`], which `SPIKE_FRAME_COST`'s rows carry, so a swap's cost is read
//! there.
//!
//! The player comes back to it with the plan's `hits` ([`taken`]).
//!
//! The plan's `hand` works the start screen as a player's mouse does, from what lies under the pointer
//! on ([`move_hand`]).

use std::collections::VecDeque;

use bevy::camera::RenderTarget;
use bevy::input::mouse::MouseScrollUnit;
use bevy::input::touch::TouchPhase;
use bevy::picking::pointer::{Location, PointerAction, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::ui::IsDefaultUiCamera;
use bevy::window::PrimaryWindow;

use super::{Capture, FrameEpoch, WARM_UP, capture, clock, plan};
use crate::battle_mode::Lineup;
use crate::damage::KnockoutHit;
use crate::damage_cam::delivery::ExplanationKey;
use crate::damage_cam::hits::{HitsTaken, TakenHit};
use crate::damage_cam::wire::TankLife;
use crate::flow::Flow;
use crate::garage::{self, Eye, Garage};
use crate::kind::Kind;
use crate::{CombatantId, CombatantLife, ShotId};

#[derive(Resource)]
struct Tour {
    /// The stops to come, by time.
    ahead: VecDeque<Stop>,
    /// What the hand has still to do, by time, and where it is.
    hand: VecDeque<plan::HandCue>,
    pointer: Vec2,
    /// The app second the Garage opened, once it has.
    opened: Option<f32>,
}

struct Stop {
    at: f32,
    tank: Kind,
    eye: Eye,
}

/// Mounted by the client that opens in the Garage, after its [`Garage`] and [`Lineup`]; inert unless
/// the plan lists `garage` stops.
pub(crate) fn garage_plugin(app: &mut App) {
    let Some(plan) = super::plan().filter(|plan| !plan.garage.is_empty()) else {
        return;
    };
    let lineup = app.world().resource::<Lineup>();
    let tour = (plan.garage.iter().map(|stop| admit(stop, lineup)))
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_else(|error| plan::refuse(plan::PlanError::Field(error)));
    let kept = (plan.frames.as_ref()).map(|frames| frames.out.with_file_name(garage::FILE));
    if let Some(earlier) = &kept
        && let Err(error) = std::fs::remove_file(earlier)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        plan::refuse(plan::PlanError::Field(format!(
            "frames.out: {} is an earlier run's and cannot be removed: {error}",
            earlier.display()
        )));
    }
    let garage = Garage::kept(kept, lineup);
    app.insert_resource(garage)
        .insert_resource(taken(&plan.hits))
        .insert_resource(Tour {
            ahead: tour.into(),
            hand: plan.hand.clone().into(),
            pointer: Vec2::ZERO,
            opened: None,
        })
        .insert_resource(FrameEpoch(None))
        .add_systems(
            Update,
            (tour_garage, move_hand)
                .chain()
                .before(capture)
                .before(crate::shell_choice::fit)
                .before(garage::SetDown)
                .in_set(clock::Cues),
        );
}

/// The game's damage model: hits of no battle, a shot each.
fn taken(cues: &[plan::TakenCue]) -> HitsTaken {
    let mut hits = HitsTaken::default();
    for (cue, fire_tick) in cues.iter().zip(1..) {
        let shot = ShotId {
            combatant: CombatantId(0),
            weapon: 0,
            fire_tick,
        };
        let struck = TankLife {
            combatant: CombatantId(1),
            life: CombatantLife(0),
        };
        let hit = TakenHit {
            by: cue.by.clone(),
            left: Some(cue.left.clone()),
            report: cue.report.whole().clone(),
        };
        hits.take(None, ExplanationKey::of_struck(shot, struck, 0), hit);
        if cue.knocked_out {
            hits.note_knockout(&KnockoutHit { shot, encounter: 0 });
        }
    }
    hits
}

fn admit(stop: &plan::GarageStop, lineup: &Lineup) -> Result<Stop, String> {
    let named = Garage::stated(Some(&stop.tank), lineup)
        .map_err(|error| format!("garage at {} s: {error}", stop.at))?;
    let eye = match stop.eye {
        None => Eye::opening(),
        Some(place) => Eye::at(place).ok_or_else(|| {
            format!(
                "garage at {} s: no player looks from eye {place:?}; `eye` and `baked.view` in \
                 assets/garage/room.ron say how near, far, high and low they can",
                stop.at
            )
        })?,
    };
    Ok(Stop {
        at: stop.at,
        tank: named.tank().share(),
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
    mut eye: ResMut<Eye>,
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
            stop.tank.id(),
            real.elapsed_secs_f64()
        );
        if garage.tank().id() != stop.tank.id() {
            garage.pick(&stop.tank);
        }
        *eye = stop.eye;
    }
}

/// Do the hand's next cue, once it is due. It is given to picking on the view the start screen is laid
/// out for, since that view may draw into the capture's image, where a pointer in the window finds
/// nothing. One cue a frame: picking looks under the pointer once a frame.
fn move_hand(
    time: Res<Time>,
    mut tour: ResMut<Tour>,
    views: Query<&RenderTarget, With<IsDefaultUiCamera>>,
    windows: Query<Entity, With<PrimaryWindow>>,
    mut inputs: MessageWriter<PointerInput>,
) {
    let Some(opened) = tour.opened else {
        return; // Still loading and warming up.
    };
    let Ok(view) = views.single() else {
        return; // Another screen shows; the hand waits for the Garage's.
    };
    let Some(target) = view.normalize(windows.single().ok()) else {
        return; // The window is closing.
    };
    let now = time.elapsed_secs() - opened;
    let Some(cue) = tour.hand.pop_front_if(|cue| cue.at <= now) else {
        return;
    };
    info!("capture: the hand at {} s: {:?}", cue.at, cue.does);
    let action = match cue.does {
        plan::Hand::Move(right, below) => {
            let to = Vec2::new(right, below);
            let delta = to - tour.pointer;
            tour.pointer = to;
            PointerAction::Move { delta }
        }
        plan::Hand::Press => PointerAction::Press(PointerButton::Primary),
        plan::Hand::Release => PointerAction::Release(PointerButton::Primary),
        plan::Hand::Wheel(notch) => PointerAction::Scroll {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y: notch,
            phase: TouchPhase::Moved,
        },
    };
    let location = Location {
        target,
        position: tour.pointer,
    };
    inputs.write(PointerInput::new(PointerId::Mouse, location, action));
}
