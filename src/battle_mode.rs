//! The Battle mode's data, `assets/modes/battle.ron`: the one home of the mode's tunables, parsed
//! and checked while an app is composed, so bad data stops startup. Every tank of the game is of the
//! mode's [`Lineup`]: a player picks theirs, bots and offline scenes are dealt theirs. The server
//! alone runs the mode's clock, its spawn distances and its respawn wait. A dev tool's lineup is the
//! one kind its own data file names.

use std::time::Duration;

use bevy::prelude::*;

use crate::kind::{Kind, Kinds};

/// The file as written. Every field is required: no code default stands in for mode data.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    lineup: Vec<String>,
    target_distance_m: f32,
    minimum_distance_m: f32,
    respawn_wait_s: f32,
    combat_s: f32,
    late_join_s: f32,
    results_s: f32,
}

/// The checked mode.
#[derive(Debug)]
pub(crate) struct BattleMode {
    /// The folder of each kind a Battle may field, in order.
    lineup: Vec<String>,
    pub(crate) spawn: SpawnRule,
    /// From a tank's knockout until its player's respawn opens.
    pub(crate) respawn_wait: Duration,
    pub(crate) combat: Duration,
    pub(crate) late_join: Duration,
    pub(crate) results: Duration,
}

/// The mode's spawn distances, in horizontal metres: `minimum_distance_m` positive and finite,
/// `target_distance_m` finite and at least it.
#[derive(Debug)]
pub(crate) struct SpawnRule {
    pub(crate) target_distance_m: f32,
    pub(crate) minimum_distance_m: f32,
}

/// The kinds this app may field, in its data's order; at least one. A client takes no tank of another
/// kind: it asks for the views and sounds of these alone, before the first frame.
#[derive(Resource)]
pub(crate) struct Lineup(Vec<Kind>);

impl Lineup {
    /// The kinds `ids` name, in their order. No name, or one no tank folder answers to, stops startup
    /// with `field`, the file and the field that hold them.
    pub(crate) fn named<'a>(
        field: &str,
        ids: impl IntoIterator<Item = &'a str>,
        kinds: &Kinds,
    ) -> Self {
        let named = |id| {
            (kinds.named(id))
                .unwrap_or_else(|unknown| panic!("{field}: {unknown}"))
                .share()
        };
        let kinds: Vec<Kind> = ids.into_iter().map(named).collect();
        assert!(!kinds.is_empty(), "{field}: name at least one tank folder");
        Self(kinds)
    }

    /// The same lineup for the wire's reader, which reaches no resource.
    pub(crate) fn share(&self) -> Self {
        Self(self.0.iter().map(Kind::share).collect())
    }

    /// The `nth` kind in order, counted from 0; past the last the order starts over. It is a tank
    /// nobody picked: a bot's, an offline scene's, a new player's first.
    pub(crate) fn deal(&self, nth: usize) -> &Kind {
        &self.0[nth % self.0.len()]
    }

    /// The kind it fields at `place` among the shipped ones ([`Kind::place`]), which is what a peer
    /// sends of one.
    pub(crate) fn at_place(&self, place: u8) -> Option<&Kind> {
        self.0.iter().find(|kind| kind.place() == place)
    }

    /// Each kind it fields, once.
    pub(crate) fn kinds(&self) -> impl Iterator<Item = &Kind> {
        let earlier =
            move |nth: usize, kind: &Kind| self.0[..nth].iter().any(|k| k.id() == kind.id());
        (self.0.iter().enumerate())
            .filter(move |&(nth, kind)| !earlier(nth, kind))
            .map(|(_, kind)| kind)
    }

    /// The contact radius (m) of the widest kind it fields: tanks set twice this apart clear each
    /// other whichever kinds they are.
    pub(crate) fn contact_radius(&self) -> f32 {
        (self.0.iter())
            .map(|kind| kind.body().contact_radius())
            .fold(0.0, f32::max)
    }
}

#[cfg(test)]
impl Lineup {
    /// `kinds` in their order, for a test that makes one.
    pub(crate) fn of_each(kinds: impl IntoIterator<Item = Kind>) -> Self {
        Self(kinds.into_iter().collect())
    }

    /// `kind` alone, for a test whose tanks must be of it.
    pub(crate) fn of(kind: &Kind) -> Self {
        Self::of_each([kind.share()])
    }

    /// Every shipped kind once, for a test that needs tanks that differ.
    pub(crate) fn of_every_shipped_kind() -> Self {
        Self::of_each(crate::kind::shipped_kinds().map(Kind::share))
    }
}

/// Field every tank of this app from the shipped mode's lineup. Mounted after [`crate::kind::plugin`].
pub(crate) fn plugin(app: &mut App) {
    let lineup = BattleMode::shipped().lineup(app.world().resource::<Kinds>());
    app.insert_resource(lineup);
}

/// The shipped mode's text. The handshake holds both peers to it.
pub(crate) const BATTLE_RON: &str = include_str!("../assets/modes/battle.ron");

impl BattleMode {
    /// The shipped mode.
    pub(crate) fn shipped() -> Self {
        Self::parse(BATTLE_RON)
    }

    /// The kinds the mode names.
    pub(crate) fn lineup(&self, kinds: &Kinds) -> Lineup {
        let ids = self.lineup.iter().map(String::as_str);
        Lineup::named("assets/modes/battle.ron: lineup", ids, kinds)
    }

    pub(crate) fn parse(text: &str) -> Self {
        let written: Written =
            ron::from_str(text).unwrap_or_else(|err| panic!("assets/modes/battle.ron: {err}"));
        assert!(
            written.minimum_distance_m.is_finite()
                && written.minimum_distance_m > 0.0
                && written.target_distance_m.is_finite()
                && written.target_distance_m >= written.minimum_distance_m,
            "assets/modes/battle.ron: minimum_distance_m must be positive and finite; \
             target_distance_m must be finite and at least minimum_distance_m — fix the mode data"
        );
        let seconds = |field, value, allow_zero| {
            let duration = Duration::try_from_secs_f32(value).unwrap_or_else(|err| {
                panic!("assets/modes/battle.ron: {field} must be finite, nonnegative seconds ({err}) — fix the mode data")
            });
            assert!(
                allow_zero || !duration.is_zero(),
                "assets/modes/battle.ron: {field} must be positive — fix the mode data"
            );
            duration
        };
        let respawn_wait = seconds("respawn_wait_s", written.respawn_wait_s, true);
        let combat = seconds("combat_s", written.combat_s, false);
        let late_join = seconds("late_join_s", written.late_join_s, true);
        let results = seconds("results_s", written.results_s, false);
        assert!(
            late_join <= combat,
            "assets/modes/battle.ron: late_join_s must not exceed combat_s — fix the mode data"
        );
        Self {
            lineup: written.lineup,
            spawn: SpawnRule {
                target_distance_m: written.target_distance_m,
                minimum_distance_m: written.minimum_distance_m,
            },
            respawn_wait,
            combat,
            late_join,
            results,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lineup deals the kinds its mode names, each in its turn and from the first again after the
    /// last. One it cannot field is refused saying the file, the field and the folders there are:
    /// one that dropped or replaced a name would field other tanks than its data says. Fixture
    /// lineup: every shipped folder.
    #[test]
    fn a_lineup_deals_the_named_kinds_in_order_and_refuses_one_it_cannot_field() {
        let kinds = crate::kind::shipped();
        let ids: Vec<&str> = crate::kind::shipped_ids().collect();
        assert!(ids.len() > 1, "the fixture needs two kinds");
        let naming = |ids: &[&str]| {
            let mut mode = BattleMode::parse(include_str!("net/fixtures/battle-short.ron"));
            mode.lineup = ids.iter().map(|&id| id.to_owned()).collect();
            mode
        };
        let lineup = naming(&ids).lineup(kinds);
        for (nth, id) in ids.iter().cycle().take(2 * ids.len()).enumerate() {
            assert_eq!(lineup.deal(nth).id(), *id, "tank {nth}");
        }
        let refusal = |ids: &[&str]| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| naming(ids).lineup(kinds)))
                .err()
                .expect("a lineup that cannot be fielded stops startup")
                .downcast_ref::<String>()
                .expect("a formatted refusal")
                .clone()
        };
        let field = "assets/modes/battle.ron: lineup";
        let unknown = refusal(&["no such tank"]);
        for word in [field, "no such tank"].iter().chain(&ids) {
            assert!(unknown.contains(word), "{word}: {unknown}");
        }
        let empty = refusal(&[]);
        assert!(empty.contains(field), "{empty}");
    }

    /// Invalid mode data must stop the server before players join, rather than invent tuning: a
    /// missing field, an unknown one, distances out of order or not finite, and a respawn wait that is
    /// negative or not finite are all refused. The shipped file parses.
    #[test]
    fn mode_data_is_required_finite_and_ordered() {
        let valid = include_str!("net/fixtures/battle-short.ron");
        BattleMode::parse(valid);
        for (field, written, invalid) in [
            ("minimum_distance_m", "20.0", "0.0"),
            ("minimum_distance_m", "20.0", "NaN"),
            ("target_distance_m", "40.0", "10.0"),
            ("target_distance_m", "40.0", "inf"),
            ("respawn_wait_s", "0.125", "-1.0"),
            ("respawn_wait_s", "0.125", "NaN"),
            ("combat_s", "1.0", "0.0"),
            ("combat_s", "1.0", "inf"),
            ("late_join_s", "0.5", "2.0"),
            ("late_join_s", "0.5", "-1.0"),
            ("results_s", "0.25", "0.0"),
        ] {
            let text = valid.replace(
                &format!("{field}: {written}"),
                &format!("{field}: {invalid}"),
            );
            let failure = std::panic::catch_unwind(|| BattleMode::parse(&text))
                .expect_err("invalid mode data refuses startup");
            let message = match failure.downcast_ref::<String>() {
                Some(message) => message.as_str(),
                None => failure.downcast_ref::<&str>().expect("string data refusal"),
            };
            assert!(
                message.contains("assets/modes/battle.ron") && message.contains(field),
                "{message}"
            );
        }
        for text in [
            "()".to_owned(),
            valid.replace("    results_s: 0.25,", ""),
            valid.replace("    results_s: 0.25,", "    results_s: 0.25, extra: 1,"),
        ] {
            assert!(std::panic::catch_unwind(|| BattleMode::parse(&text)).is_err());
        }
        BattleMode::shipped();
    }
}
