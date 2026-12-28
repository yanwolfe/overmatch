//! Which shell lies in which place, for the eye alone: the game counts them by group and by kind
//! ([`ShellSupply`]) and knows no more.

use serde::Deserialize;

use crate::spec::StowageEntry;
use crate::tank::loading::{Racks, ShellSupply};

/// Places in a row to which a tank's drawings give one kind of shell.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Run {
    pub(super) count: u16,
    /// A round the sheet stows.
    pub(super) shell: String,
    /// Whether no other kind fits there.
    #[serde(default)]
    pub(super) only: bool,
}

/// Room for one shell.
pub(super) struct Place {
    /// By its place among the sheet's, as the kinds are.
    pub(super) group: usize,
    pub(super) drawn: usize,
    pub(super) only: bool,
}

/// The places `groups` write, in the order they fill, for a gun with `stowage` in `racks`. Refuses other
/// groups than the sheet's, a shell it does not carry, and places some load the sheet admits would not fit.
pub(super) fn room(
    groups: &[Vec<Run>],
    stowage: &[StowageEntry],
    racks: &Racks,
) -> Result<Vec<Place>, String> {
    let sheet: Vec<u16> = racks.groups().iter().map(|group| group.places).collect();
    let written: Vec<u16> = (groups.iter())
        .map(|runs| runs.iter().map(|run| run.count).sum())
        .collect();
    if written != sheet {
        return Err(format!(
            "places: {written:?} of them, and the sheet has {sheet:?}"
        ));
    }
    let mut places = Vec::new();
    for (group, run) in
        (groups.iter().enumerate()).flat_map(|(nth, runs)| runs.iter().map(move |run| (nth, run)))
    {
        let drawn = (stowage.iter().position(|stowed| stowed.round == run.shell))
            .ok_or_else(|| format!("places: the sheet stows no {:?}", run.shell))?;
        let only = run.only;
        places.extend((0..run.count).map(|_| Place { group, drawn, only }));
    }
    let Some(narrow) = places.iter().find(|place| place.only) else {
        return Ok(places);
    };
    // The game fills the groups in their order, whatever the kinds, and holds each kind to its own most.
    let wide = places.iter().filter(|place| !place.only).count();
    let others: usize = (stowage.iter().enumerate())
        .filter(|&(kind, _)| kind != narrow.drawn)
        .map(|(_, stowed)| {
            stowed
                .most
                .as_ref()
                .map_or(places.len(), |most| most.0.into())
        })
        .sum();
    let last = groups.len() - 1;
    let one_kind_at_the_end = (places.iter().filter(|place| place.only))
        .all(|place| place.drawn == narrow.drawn && place.group == last);
    if others > wide || !one_kind_at_the_end {
        return Err(format!(
            "places: `only` leaves {wide} for the other kinds, and the sheet lets {others} of them come \
             along; it is for one kind, in the last group, where the others fit at their `most`"
        ));
    }
    Ok(places)
}

/// The kind that lies in each of `places`, which are in the order they fill and empty from the end. A place
/// holds the kind its drawings give it while there is one, the places no other kind fits first, and then
/// whatever is left.
pub(super) fn lie(places: &[Place], supply: &ShellSupply) -> Vec<Option<usize>> {
    let (mut rest, mut room) = (supply.left().to_vec(), supply.lying().to_vec());
    if let Some(in_the_gun) = supply.chambered() {
        rest[usize::from(in_the_gun)] -= 1;
    }
    // Each group's first places are taken, but for one that no shell left would fit.
    let mut picky = vec![0; rest.len()];
    let taken: Vec<bool> = (places.iter())
        .map(|place| {
            let kind = place.drawn;
            let fits = !place.only || picky[kind] < rest[kind];
            let taken = room[place.group] > 0 && fits;
            room[place.group] -= u16::from(taken);
            picky[kind] += u16::from(taken && place.only);
            taken
        })
        .collect();
    let mut lies = vec![None; places.len()];
    let rounds: [fn(&Place, &[u16]) -> Option<usize>; 3] = [
        |place, _| place.only.then_some(place.drawn),
        |place, _| Some(place.drawn),
        |_, rest| rest.iter().position(|&left| left > 0),
    ];
    for pick in rounds {
        for ((place, &taken), lies) in places.iter().zip(&taken).zip(&mut lies) {
            let kind = pick(place, &rest).filter(|&kind| taken && lies.is_none() && rest[kind] > 0);
            if let Some(kind) = kind {
                rest[kind] -= 1;
                *lies = Some(kind);
            }
        }
    }
    assert_eq!(
        (rest.iter().sum::<u16>(), room.iter().sum::<u16>()),
        (0, 0),
        "`room` refuses places that some load the sheet admits would not fit"
    );
    lies
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provenance::Sourced;
    use crate::sim_tick::TickSpan;
    use crate::tank::loading::{PlaceGroup, Refill};

    /// Whatever load the sheet admits, every shell that is not in the gun lies in one place, and in one it
    /// fits; and the usual load lies as the drawings have it. The player reads the picture as what they take
    /// along. Fixture: two groups, the last with three places that take the first kind alone. Mutants: a
    /// narrow place given away, the shell in the gun drawn a second time, a shell left out where a narrow
    /// place stays empty.
    #[test]
    fn every_shell_lies_in_one_place_that_takes_it() {
        let run = |count, shell: &str, only| Run {
            count,
            shell: shell.into(),
            only,
        };
        let groups = [
            vec![run(3, "a", false), run(4, "b", false)],
            vec![run(5, "b", false), run(3, "a", true)],
        ];
        let stowed = |round: &str, count, most: Option<u16>| StowageEntry {
            round: round.into(),
            count: Sourced(count),
            most: most.map(Sourced),
        };
        let stowage = [stowed("a", 6, None), stowed("b", 9, Some(12))];
        let group = |places, ticks| PlaceGroup {
            places,
            load: TickSpan::of(ticks),
        };
        let refill = Refill {
            span: TickSpan::of(30),
            by: Vec::new(),
        };
        let racks = Racks::new(vec![group(7, 20), group(8, 34)], Some(refill)).unwrap();
        let places = room(&groups, &stowage, &racks).unwrap();

        for (a, b) in (0..=15_u16).flat_map(|a| (0..=12.min(15 - a)).map(move |b| (a, b))) {
            let supply = ShellSupply::stowed(&racks, &[a, b]);
            let lies = lie(&places, &supply);
            for (kind, shells) in [a, b].into_iter().enumerate() {
                let lying = lies.iter().filter(|lies| **lies == Some(kind)).count();
                let in_the_gun = supply.chambered().map(usize::from) == Some(kind);
                let shells = usize::from(shells);
                assert_eq!(lying + usize::from(in_the_gun), shells, "{a} and {b}");
            }
            for (place, lies) in places.iter().zip(&lies) {
                let as_drawn = lies.is_none_or(|kind| kind == place.drawn);
                assert!(as_drawn || !place.only && (a, b) != (6, 9), "{a} and {b}");
            }
        }

        let more = [stowed("a", 6, None), stowed("b", 9, Some(13))];
        assert!(room(&groups, &more, &racks).is_err(), "no room for 13 of b");
    }
}
