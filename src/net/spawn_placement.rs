//! Automatic server spawn selection. Map data owns candidates; mode data owns distances.

use bevy::prelude::*;

use crate::battle_mode::SpawnRule;
use crate::random::Draws;

/// The server's rule and its draws: placement is sent as authoritative state rather than derived by
/// clients.
#[derive(Resource)]
pub(super) struct SpawnPlacement {
    rule: SpawnRule,
    draws: Draws,
}

impl SpawnPlacement {
    pub(super) fn new(rule: SpawnRule) -> Self {
        Self {
            rule,
            draws: Draws::unforeseen("server spawn placement"),
        }
    }

    /// The place among `places` for a tank to join the tanks `in_action`, or None while there is
    /// none. `places` are free ground: `server::FreeGround` keeps every tank clear of every other.
    pub(super) fn choose(&mut self, places: &[Vec2], in_action: &[Vec2]) -> Option<Vec2> {
        if places.is_empty() {
            return None;
        }
        let alone_index = if in_action.is_empty() {
            self.draws.below(places.len())
        } else {
            0 // No random draw is consumed when another tank is in action.
        };
        choose_spawn(places, in_action, &self.rule, alone_index)
    }
}

/// Choose the place whose nearest tank in action is closest to the mode's target distance, excluding
/// those inside its minimum. Distances are horizontal metres; ties use the places' order. With no
/// tank in action, `alone_index` is the server's random draw into the nonempty places. This function
/// has no RNG or world side effects.
///
/// When every place is inside the minimum, returns `None`: the caller defers the spawn and retries
/// against the next positions. It never relaxes the minimum or invents another place.
fn choose_spawn(
    places: &[Vec2],
    in_action: &[Vec2],
    rule: &SpawnRule,
    alone_index: usize,
) -> Option<Vec2> {
    if in_action.is_empty() {
        return Some(places[alone_index]);
    }
    places
        .iter()
        .filter_map(|&point| {
            let nearest = in_action
                .iter()
                .map(|&tank| point.distance(tank))
                .fold(f32::INFINITY, f32::min);
            (nearest >= rule.minimum_distance_m)
                .then_some((point, (nearest - rule.target_distance_m).abs()))
        })
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(point, _)| point)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle_mode::BattleMode;

    // ASSUMED fixture distances for an arbitrary mode, deliberately unlike the shipped tuning.
    fn rule() -> SpawnRule {
        SpawnRule {
            target_distance_m: 40.0,
            minimum_distance_m: 20.0,
        }
    }

    fn points(xz: &[[f32; 2]]) -> Vec<Vec2> {
        xz.iter().copied().map(Vec2::from_array).collect()
    }

    /// Joining and respawning players rely on distance to the NEAREST live tank, not the first
    /// tank, the furthest one, or distance from the origin. A closer-to-target candidate wins.
    #[test]
    fn the_nearest_tank_distance_closest_to_the_target_wins() {
        let points = points(&[[40.0, 0.0], [0.0, 70.0], [80.0, 0.0], [0.0, 25.0]]);
        assert_eq!(
            choose_spawn(&points, &[Vec2::ZERO, Vec2::new(45.0, 0.0)], &rule(), 0),
            Some(Vec2::new(80.0, 0.0)),
        );
    }

    /// The minimum protects automatic placement even when a prohibited point is closer to the
    /// target; equality at the minimum is allowed. Mutant: scoring before exclusion picks inside.
    #[test]
    fn an_inside_minimum_point_never_beats_an_available_point() {
        let candidates = points(&[[19.0, 0.0], [100.0, 0.0]]);
        assert_eq!(
            choose_spawn(&candidates, &[Vec2::ZERO], &rule(), 0),
            Some(Vec2::new(100.0, 0.0))
        );
        let boundary = points(&[[20.0, 0.0]]);
        assert_eq!(
            choose_spawn(&boundary, &[Vec2::ZERO], &rule(), 0),
            Some(Vec2::new(20.0, 0.0))
        );
    }

    /// A crowded map defers the spawn; it must never weaken the mode's minimum for a player.
    #[test]
    fn all_points_inside_the_minimum_defer_the_spawn() {
        assert_eq!(
            choose_spawn(
                &points(&[[0.0, 0.0], [19.0, 0.0]]),
                &[Vec2::ZERO],
                &rule(),
                0
            ),
            None
        );
    }

    /// Alone players can draw every authored point, and the same seed reproduces their sequence.
    /// Mutant: always choosing the first point loses coverage; client-local entropy loses replay.
    #[test]
    fn alone_any_authored_point_can_be_chosen_from_the_server_seed() {
        let points = points(&[[0.0, 0.0], [10.0, 20.0], [-30.0, 0.0]]);
        for (index, &point) in points.iter().enumerate() {
            assert_eq!(choose_spawn(&points, &[], &rule(), index), Some(point));
        }
        let mut a = SpawnPlacement {
            rule: rule(),
            draws: Draws::seeded(42),
        };
        let mut b = SpawnPlacement {
            rule: rule(),
            draws: Draws::seeded(42),
        };
        let mut seen = Vec::new();
        for _ in 0..100 {
            let selected = a
                .choose(&points, &[])
                .expect("nonempty points with no live tanks");
            assert_eq!(Some(selected), b.choose(&points, &[]));
            if !seen.contains(&selected) {
                seen.push(selected);
            }
        }
        assert_eq!(seen.len(), points.len());
    }
    /// A full stationary lobby must spawn without requiring an earlier player to move. Each
    /// possible first random point is exercised; subsequent spawns use the production rule.
    /// This is a map/mode/capacity contract, independent of the tank's identity or geometry.
    #[test]
    fn authored_points_admit_a_full_stationary_lobby_from_every_first_point() {
        let manifest = crate::map::tests::shipped_manifest();
        let mode = BattleMode::shipped();
        // Fixture lobby size: the owner's early-access capacity decision (#220).
        let capacity = 30;
        let points = manifest.spawn_points.as_slice();
        for first in 0..points.len() {
            let mut live = Vec::new();
            for _ in 0..capacity {
                let point = choose_spawn(points, &live, &mode.spawn, first)
                    .expect("author map points far enough apart to admit the configured capacity");
                live.push(point);
            }
        }
    }
}
