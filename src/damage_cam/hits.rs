//! The hits the player's own tanks took in the last battle, for the page that shows them in the Garage
//! (`super::pen_cam::game::page`): every record that reached the player, from the battle's first. The game's damage model,
//! game state only.
//!
//! [`super::delivery::ShotExplanations`] serves the views of a battle, drops its oldest and begins anew with every
//! connection. Nothing is dropped here, and a link that is lost and found again loses none: they go as the player joins
//! a match, or with the first hit of its next battle.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;

use super::PenetrationReport;
use super::delivery::{ExplanationKey, ShotKey, shot_key};
use crate::damage::KnockoutHit;

/// A hit as the page lists it.
pub(crate) struct TakenHit {
    /// Who fired, and the battle's clock at the contact, both as the match writes them; no clock where the match had none.
    pub(crate) by: String,
    pub(crate) left: Option<String>,
    pub(crate) report: PenetrationReport,
}

/// The hits taken, in the order they were fired.
#[derive(Resource, Default)]
pub(crate) struct HitsTaken {
    /// The number of their battle in its match; `None` until one is known.
    battle: Option<u32>,
    hits: BTreeMap<ExplanationKey, TakenHit>,
    /// What decided the player's knockouts: each names its hit, and may come before the hit's record.
    knockouts: BTreeSet<(ShotKey, u32)>,
}

impl HitsTaken {
    /// Keep `hit`, taken in `battle`: `None` where the match has none, or its state is not here yet, as just after a link
    /// was lost and found again. Only another battle clears those before it.
    pub(crate) fn take(&mut self, battle: Option<u32>, key: ExplanationKey, hit: TakenHit) {
        if let Some(battle) = battle
            && (self.battle.replace(battle)).is_some_and(|before| before != battle)
        {
            self.hits.clear();
        }
        self.hits.insert(key, hit);
    }

    pub(crate) fn note_knockout(&mut self, by: &KnockoutHit) {
        self.knockouts.insert((shot_key(by.shot), by.encounter));
    }

    /// Each hit, and whether it knocked the tank out.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&TakenHit, bool)> {
        (self.hits.iter()).map(|(key, hit)| (hit, self.knockouts.contains(&key.encounter())))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }
}

/// The player joins another match.
pub(crate) fn forget(mut hits: ResMut<HitsTaken>) {
    *hits = default();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage_cam::delivery::tests::{SHOOTER, STRUCK, report};
    use crate::damage_cam::wire::TankLife;
    use crate::{CombatantLife, ShotId};

    fn shot(fire_tick: u32) -> ShotId {
        ShotId {
            combatant: SHOOTER,
            weapon: 0,
            fire_tick,
        }
    }

    fn take(hits: &mut HitsTaken, battle: Option<u32>, fire_tick: u32) {
        let life = TankLife {
            combatant: STRUCK,
            life: CombatantLife(0),
        };
        let hit = TakenHit {
            by: fire_tick.to_string(),
            left: None,
            report: report("s2_stopped_mantlet"),
        };
        hits.take(
            battle,
            ExplanationKey::of_struck(shot(fire_tick), life, 0),
            hit,
        );
    }

    fn listed(hits: &HitsTaken) -> Vec<(&str, bool)> {
        hits.iter()
            .map(|(hit, is_out)| (&*hit.by, is_out))
            .collect()
    }

    /// The knockout a tank names marks its own hit, whichever of the two arrives first, and lists nothing by itself: the
    /// page opens what it lists. Mutants: a knockout that looks for its hit once; a row for a knockout without a record.
    #[test]
    fn a_knockout_marks_its_hit_in_either_order_and_lists_none() {
        let knockout = |fire_tick| KnockoutHit {
            shot: shot(fire_tick),
            encounter: 0,
        };
        let mut hits = HitsTaken::default();
        hits.note_knockout(&knockout(7));
        assert!(hits.is_empty());
        for fire_tick in [3, 7, 9] {
            take(&mut hits, Some(1), fire_tick);
        }
        hits.note_knockout(&knockout(9));
        assert_eq!(listed(&hits), [("3", false), ("7", true), ("9", true)]);
    }

    /// The page shows one battle: the first hit of the next one clears those before it, and not that one's start, in which
    /// the player may still leave to look at them. Mutant: hits of two battles under one clock.
    #[test]
    fn the_next_battles_first_hit_clears_the_list() {
        let mut hits = HitsTaken::default();
        take(&mut hits, Some(1), 3);
        take(&mut hits, Some(1), 4);
        take(&mut hits, Some(2), 9);
        assert_eq!(listed(&hits), [("9", false)]);
    }

    /// A hit that arrives before the battle's state does, as after a reconnection, goes with the others, and so does the
    /// one after it: the player looks for the whole battle. Mutants: no number taken for another battle's; the battle's own
    /// number forgotten with it.
    #[test]
    fn a_hit_of_no_known_battle_clears_nothing() {
        let mut hits = HitsTaken::default();
        for (battle, fire_tick) in [(None, 1), (Some(1), 2), (None, 3), (Some(1), 4)] {
            take(&mut hits, battle, fire_tick);
        }
        assert_eq!(listed(&hits).len(), 4);
        take(&mut hits, None, 5);
        take(&mut hits, Some(2), 9);
        assert_eq!(listed(&hits), [("9", false)]);
    }
}
