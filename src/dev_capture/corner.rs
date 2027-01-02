//! The game's damage-model view, game state only: offline replay evidence for corner shaders.
//! The shooter projection is encoded and decoded at plan admission, then stored at its cue.
//! No round flies and no simulated HP pool changes. A plan's `hits` are admitted here too, for the page that shows a
//! player the hits they took.

use bevy::prelude::*;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::LazyLock;

use crate::battle_mode::{BattleMode, Lineup};
use crate::damage_cam::PenetrationReport;
use crate::damage_cam::delivery::ShotExplanations;
use crate::damage_cam::wire::{CodecError, ShooterReplay, TankLife};
use crate::kind::Kinds;
use crate::tank::{Controlled, Tank};
use crate::{CombatantId, CombatantLife, ShotClock, ShotId};

/// The game's damage-model replay payload, admitted against this build before play.
#[derive(Deserialize, Clone, Debug)]
#[serde(try_from = "PathBuf")]
pub(crate) struct ReplayReport {
    path: PathBuf,
    payload: ShooterReplay,
    report: PenetrationReport,
}

impl ReplayReport {
    /// The whole of it, as the struck tank's player has it.
    pub(super) fn whole(&self) -> &PenetrationReport {
        &self.report
    }
}

impl TryFrom<PathBuf> for ReplayReport {
    type Error = String;

    fn try_from(path: PathBuf) -> Result<Self, Self::Error> {
        let refusal = |error| {
            format!(
                "corner.report {}: {error}; use a report from this build, of a tank that assets/modes/battle.ron fields",
                path.display()
            )
        };
        let report = PenetrationReport::load(&path).map_err(refusal)?;
        let lineup = LINEUP.as_ref().map_err(|fault| refusal(fault.clone()))?;
        let payload = payload(lineup, &report).map_err(|error| refusal(error.to_string()))?;
        Ok(Self {
            path,
            payload,
            report,
        })
    }
}

/// A plan is read before there is an app to hold the kinds.
static LINEUP: LazyLock<Result<Lineup, String>> = LazyLock::new(|| {
    (Kinds::load(&crate::assets::asset_root()))
        .map(|kinds| BattleMode::shipped().lineup(&kinds))
        .map_err(|findings| crate::bake::render(&findings))
});

/// `report` as the corner is sent it. Refused of a tank `lineup` does not field, of which the corner has no form to draw.
fn payload(lineup: &Lineup, report: &PenetrationReport) -> Result<ShooterReplay, CodecError> {
    ShooterReplay::build(&crate::kind::shot_vocabulary(lineup.kinds()), report)
}

#[derive(Resource)]
struct Replay {
    at: f32,
    report: Option<ReplayReport>,
}

pub(crate) fn offline_corner_plugin(app: &mut App) {
    let Some(cue) = super::plan().and_then(|plan| plan.corner.as_ref()) else {
        return;
    };
    install(app, cue);
}

pub(super) fn install(app: &mut App, cue: &super::plan::CornerReplay) {
    info!(
        "capture: game's damage-model corner replay {} at {} s",
        cue.report.path.display(),
        cue.at
    );
    app.insert_resource(Replay {
        at: cue.at,
        report: Some(cue.report.clone()),
    })
    .add_systems(
        Update,
        replay
            .in_set(super::clock::Cues)
            .before(crate::damage_cam::pen_cam::game::PenCamSet),
    );
}

fn replay(
    time: Res<Time>,
    clock: Res<ShotClock>,
    mut cue: ResMut<Replay>,
    player: Query<&CombatantId, With<Controlled>>,
    opponent: Query<(&CombatantId, &CombatantLife), (With<Tank>, Without<Controlled>)>,
    mut store: ResMut<ShotExplanations>,
) {
    if time.elapsed_secs() < cue.at || cue.report.is_none() {
        return;
    }
    let Some(&shooter) = crate::tank::controlled_one(player.single()) else {
        return; // Loading has no possession; the replay waits for the offline duel.
    };
    let (&combatant, &life) = opponent.single().unwrap_or_else(|error| {
        super::plan::refuse(super::plan::PlanError::Field(format!(
            "corner: requires one opponent ({error}); use the offline duel"
        )))
    });
    let report = cue
        .report
        .take()
        .expect("an unfired replay holds its admitted payload");
    store.replay_drawn(
        report.payload,
        ShotId {
            combatant: shooter,
            weapon: 0,
            fire_tick: clock.0.raw(),
        },
        TankLife { combatant, life },
        time.elapsed_secs_f64(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage_cam::delivery::ImpactPresence;
    use crate::damage_cam::delivery::tests::{SHOOTER, STRUCK};
    use crate::damage_cam::wire::Audience;

    /// A report of a tank the lineup does not field is refused as the plan is read: the corner has no form of it, and
    /// the capture would end in a panic at its cue. Mutant: a vocabulary of every shipped kind.
    #[test]
    fn a_replay_strikes_a_tank_of_the_lineup() {
        let report = crate::damage_cam::delivery::tests::report("s8b_mg_stopped");
        let struck = report.vehicle.as_deref().unwrap();
        let struck = crate::kind::shipped().named(struck).unwrap();
        let other = crate::kind::shipped_kinds()
            .find(|kind| kind.id().tank != struck.id().tank)
            .expect("two tanks ship");
        assert!(payload(&Lineup::of(struck), &report).is_ok());
        assert!(payload(&Lineup::of(other), &report).is_err());
    }

    /// The game's damage-model capture must reach the real shooter's store once at its cue,
    /// already presented, so the corner's ordinary admission can show it without a world impact.
    #[test]
    fn the_replay_addresses_only_the_shooter_once_at_its_cue() {
        // Fixture: a positive cue independent of the shipped capture recipe.
        let cue = super::super::plan::CornerReplay {
            at: 2.0,
            report: ReplayReport::try_from(PathBuf::from("assets/dev/pen_cam/s8b_mg_stopped.ron"))
                .unwrap(),
        };
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<ShotClock>()
            .init_resource::<ShotExplanations>();
        install(&mut app, &cue);
        app.world_mut().spawn((Controlled, SHOOTER));
        app.world_mut().spawn((Tank, STRUCK, CombatantLife(0)));
        app.update();
        assert_eq!(app.world().resource::<ShotExplanations>().iter().count(), 0);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(cue.at));
        app.update();
        app.update();
        let store = app.world().resource::<ShotExplanations>();
        let entries: Vec<_> = store.iter().collect();
        assert_eq!(entries.len(), 1);
        let entry = entries[0].1;
        assert_eq!(entry.explanation.audience, Audience::Shooter);
        assert_eq!(entry.explanation.shot.combatant, SHOOTER);
        assert_eq!(entry.explanation.struck.combatant, STRUCK);
        assert_eq!(entry.presence, ImpactPresence::Presented);
    }
}
