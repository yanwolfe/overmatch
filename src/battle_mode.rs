//! The Battle mode's data, `assets/modes/battle.ron`: the one home of the mode's tunables, parsed
//! and checked while an app is composed, so bad data stops startup. Every tank of the game is of the
//! mode's [`Lineup`]: a player picks theirs, bots and offline scenes are dealt theirs. The server
//! alone runs the mode's clock, its spawn distances and its respawn wait. A dev tool's lineup is the
//! one kind its own data file names.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::prelude::*;

use crate::kind::{Kind, KindId, Kinds};
use crate::rounds::{BodyModel, RoundRegistry};

/// The file as written. Every field is required: no code default stands in for mode data.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    lineup: Vec<Fielded>,
    target_distance_m: f32,
    minimum_distance_m: f32,
    respawn_wait_s: f32,
    combat_s: f32,
    late_join_s: f32,
    results_s: f32,
}

/// A tank a Battle may field, by folder, and the years it may be fielded in: as written.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Fielded {
    tank: String,
    years: Vec<u16>,
}

/// The checked mode.
#[derive(Debug)]
pub(crate) struct BattleMode {
    /// In order; [`BattleMode::lineup`] checks it against the kinds there are.
    lineup: Vec<Fielded>,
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

/// The tanks this app may field, in its data's order: the kind of each year it may be fielded in, in
/// that order too. It holds at least one tank, each with at least one year, and none twice. A client
/// takes no tank of another kind: it asks for the views and sounds of these alone, before the first
/// frame.
#[derive(Resource)]
pub(crate) struct Lineup(Vec<Vec<Kind>>);

impl Lineup {
    /// The one kind data calls `name`, a dev tool's lineup. A name of no kind stops startup with
    /// `field`, the file and the field that hold it.
    #[cfg(feature = "dev_ui")]
    pub(crate) fn named(field: &str, name: &str, kinds: &Kinds) -> Self {
        let named = kinds.named(name);
        let kind = named.unwrap_or_else(|unknown| panic!("{field}: {unknown}"));
        Self(vec![vec![kind.share()]])
    }

    /// The same lineup for the wire's reader, which reaches no resource.
    pub(crate) fn share(&self) -> Self {
        let share = |years: &Vec<Kind>| years.iter().map(Kind::share).collect();
        Self(self.0.iter().map(share).collect())
    }

    /// The `nth` tank nobody picked, counted from 0: a bot's, an offline scene's, a new player's first.
    /// The tanks take turns, and each comes round in its next year.
    pub(crate) fn deal(&self, nth: usize) -> &Kind {
        let years = &self.0[nth % self.0.len()];
        &years[nth / self.0.len() % years.len()]
    }

    /// The kind it fields at `place` among the shipped ones ([`Kind::place`]), which is what a peer
    /// sends of one.
    pub(crate) fn at_place(&self, place: u8) -> Option<&Kind> {
        self.kinds().find(|kind| kind.place() == place)
    }

    /// Each kind it fields, once.
    pub(crate) fn kinds(&self) -> impl Iterator<Item = &Kind> {
        self.0.iter().flatten()
    }

    /// Each tank it fields, in the years it may be fielded in.
    pub(crate) fn tanks(&self) -> impl ExactSizeIterator<Item = &[Kind]> {
        self.0.iter().map(Vec::as_slice)
    }

    /// The drawn bodies of the rounds its tanks fire, each once.
    pub(crate) fn round_bodies(&self) -> Vec<&'static BodyModel> {
        let keys = self
            .kinds()
            .map(Kind::sheet)
            .flat_map(|sheet| (sheet.weapons.values()).flat_map(|weapon| sheet.round_keys(weapon)));
        let body = |key| {
            (RoundRegistry::shipped().body_model(key))
                .expect("the sheet's gate resolves every round a mount fires")
        };
        let bodies: BTreeMap<_, _> = (keys.filter_map(body))
            .map(|body| (body.name, body))
            .collect();
        bodies.into_values().collect()
    }

    /// The contact radius (m) of the widest kind it fields: tanks set twice this apart clear each
    /// other whichever kinds they are.
    pub(crate) fn contact_radius(&self) -> f32 {
        self.kinds()
            .map(|kind| kind.body().contact_radius())
            .fold(0.0, f32::max)
    }
}

#[cfg(test)]
impl Lineup {
    /// `kinds` in their order, for a test that makes one.
    pub(crate) fn of_each(kinds: impl IntoIterator<Item = Kind>) -> Self {
        let mut tanks: Vec<Vec<Kind>> = Vec::new();
        for kind in kinds {
            match (tanks.iter_mut()).find(|years| years[0].id().tank == kind.id().tank) {
                Some(years) => years.push(kind),
                None => tanks.push(vec![kind]),
            }
        }
        Self(tanks)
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

    /// The tanks the mode names. A name of no kind, a tank without a year, a tank listed twice or a
    /// year of it, or no tank at all stops startup.
    pub(crate) fn lineup(&self, kinds: &Kinds) -> Lineup {
        const FIELD: &str = "assets/modes/battle.ron: lineup";
        let mut tanks: Vec<Vec<Kind>> = Vec::new();
        for Fielded { tank, years } in &self.lineup {
            assert!(
                tanks.iter().all(|other| other[0].id().tank != *tank),
                "{FIELD}: {tank} is listed twice"
            );
            let mut fielded: Vec<Kind> = Vec::new();
            for &year in years {
                let tank = tank.clone();
                let id = KindId { tank, year };
                assert!(
                    fielded.iter().all(|kind| *kind.id() != id),
                    "{FIELD}: {id} is listed twice"
                );
                let named = kinds.named(&id.to_string());
                let kind = named.unwrap_or_else(|unknown| panic!("{FIELD}: {unknown}"));
                fielded.push(kind.share());
            }
            assert!(
                !fielded.is_empty(),
                "{FIELD}: {tank}: name at least one year"
            );
            tanks.push(fielded);
        }
        assert!(!tanks.is_empty(), "{FIELD}: name at least one tank");
        Lineup(tanks)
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

    /// A lineup deals its mode's tanks each in its turn, and a tank that comes round again in its next
    /// year. So a tank of many years stands no oftener among the bots than one of a single year, and
    /// every year is met. One that dropped, replaced or repeated a kind would field other tanks than
    /// its data says: it is refused with the file and the field. Fixture lineup: every shipped tank,
    /// its years the other way round.
    #[test]
    fn a_lineup_deals_tanks_in_turn_and_refuses_one_it_cannot_field() {
        let kinds = crate::kind::shipped();
        let mut listed: Vec<Fielded> = Vec::new();
        for kind in crate::kind::shipped_kinds() {
            let KindId { tank, year } = kind.id().clone();
            match listed.iter_mut().find(|fielded| fielded.tank == tank) {
                Some(fielded) => fielded.years.insert(0, year),
                None => listed.push(Fielded {
                    tank,
                    years: vec![year],
                }),
            }
        }
        let most = (listed.iter()).map(|fielded| fielded.years.len()).max();
        let most = most.expect("the game ships a tank");
        assert!(
            listed.len() > 1 && most > 1,
            "the fixture needs two tanks, one of them in two years"
        );
        let naming = |entries: &[(&str, &[u16])]| {
            let mut mode = BattleMode::parse(include_str!("net/fixtures/battle-short.ron"));
            mode.lineup = (entries.iter())
                .map(|&(tank, years)| Fielded {
                    tank: tank.to_owned(),
                    years: years.to_owned(),
                })
                .collect();
            mode
        };
        let entries: Vec<(&str, &[u16])> = (listed.iter())
            .map(|Fielded { tank, years }| (&**tank, &**years))
            .collect();
        let lineup = naming(&entries).lineup(kinds);
        for nth in 0..2 * most * entries.len() {
            let (tank, years) = entries[nth % entries.len()];
            let id = KindId {
                tank: tank.to_owned(),
                year: years[nth / entries.len() % years.len()],
            };
            assert_eq!(*lineup.deal(nth).id(), id, "tank {nth}");
        }
        let (tank, years) = (entries.iter())
            .find(|(_, years)| years.len() > 1)
            .expect("one of the fixture's tanks has two years");
        let cases: [(&[(&str, &[u16])], &str); 6] = [
            (&[("no such tank", &[1])], "no such tank"),
            (&[(tank, &[1])], "/1\""),
            (&[(tank, &[])], "at least one year"),
            (&[(tank, &[years[0], years[0]])], "twice"),
            (&[(tank, &years[..1]), (tank, &years[1..2])], "twice"),
            (&[], "at least one tank"),
        ];
        for (entries, told) in cases {
            let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                naming(entries).lineup(kinds)
            }));
            let refused = refused.err().expect("such a lineup stops startup");
            let refused = refused.downcast_ref::<String>();
            let refused = refused.expect("a formatted refusal");
            for word in ["assets/modes/battle.ron: lineup", told] {
                assert!(refused.contains(word), "{word}: {refused}");
            }
        }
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
