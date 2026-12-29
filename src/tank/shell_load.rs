//! What a tank takes into battle of each kind of shell. Its player chooses it in the Garage, the
//! server holds it to the tank's sheet, and the tank spawns with it
//! ([`super::loading::ShellSupply::stowed`]). The design: `.agents/docs/design/loading.md`.

use serde::{Deserialize, Serialize};

use crate::spec::TankSpec;

/// How many of each round the main gun stows, in the order of their number keys. It fits the sheet it
/// was admitted against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ShellLoad(Vec<u16>);

/// Why a tank cannot take a load along.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoadFault {
    /// It is not one count for each kind the tank's main gun stows.
    OtherKinds,
    /// More of one kind than there are places that take it.
    TooMany {
        shells: u16,
        most: u16,
    },
    Full {
        shells: u32,
        places: u32,
    },
}

impl std::fmt::Display for LoadFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OtherKinds => f.write_str("it is not of this tank's kinds of shell"),
            Self::TooMany { shells, most } => {
                write!(f, "{shells} shells of a kind that {most} places take")
            }
            Self::Full { shells, places } => write!(f, "{shells} shells for {places} places"),
        }
    }
}

impl ShellLoad {
    /// What the tank takes when nobody has chosen.
    pub(crate) fn usual(sheet: &TankSpec) -> Self {
        Self(sheet.main_gun().usual_load())
    }

    pub(crate) fn admit(counts: Vec<u16>, sheet: &TankSpec) -> Result<Self, LoadFault> {
        sheet.main_gun().check_load(&counts)?;
        Ok(Self(counts))
    }

    pub(crate) fn counts(&self) -> &[u16] {
        &self.0
    }

    /// The most shells of its kind `kind` that `sheet` takes beside the load's others.
    pub(crate) fn room(&self, kind: usize, sheet: &TankSpec) -> u16 {
        let gun = sheet.main_gun();
        let shells: u32 = self.0.iter().map(|&count| u32::from(count)).sum();
        let left = gun.shell_places() - (shells - u32::from(self.0[kind]));
        let most = gun.stowage()[kind].most.as_ref();
        most.map_or(u16::MAX, |most| most.0)
            .min(u16::try_from(left).unwrap_or(u16::MAX))
    }

    /// This load with `count` shells of its kind `kind`.
    pub(crate) fn with(
        &self,
        kind: usize,
        count: u16,
        sheet: &TankSpec,
    ) -> Result<Self, LoadFault> {
        let mut counts = self.0.clone();
        counts[kind] = count;
        Self::admit(counts, sheet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A load is outside input, from a peer and from a player's file, and the loading law counts on
    /// one that fits (`ShellSupply::stowed` panics on more shells than places). Whatever a tank's
    /// sheet says, its usual load, one kind alone up to its limit and no shell at all are taken; one
    /// more than the limit, one more than the places and another tank's kinds are refused. What a player
    /// reads can still be loaded is that same limit.
    #[test]
    fn a_load_is_taken_up_to_the_sheets_limits_and_refused_past_them() {
        for tank in crate::battle_mode::Lineup::of_every_shipped_kind().kinds() {
            let (id, sheet) = (tank.id(), tank.sheet());
            let usual = ShellLoad::usual(sheet);
            assert_eq!(
                ShellLoad::admit(usual.counts().to_vec(), sheet).as_ref(),
                Ok(&usual),
                "{id}"
            );
            let gun = sheet.main_gun();
            let (kinds, places) = (gun.stowage().len(), gun.shell_places());
            let none = ShellLoad::admit(vec![0; kinds], sheet).expect("a tank may go without");
            for (kind, stowed) in gun.stowage().iter().enumerate() {
                let limit = stowed.most.as_ref().map(|most| most.0);
                let most = limit.unwrap_or(places as u16);
                let alone = none.with(kind, most, sheet).expect("its limit is taken");
                let refused = match limit {
                    Some(most) => LoadFault::TooMany {
                        shells: most + 1,
                        most,
                    },
                    None => LoadFault::Full {
                        shells: places + 1,
                        places,
                    },
                };
                assert_eq!(
                    alone.with(kind, most + 1, sheet),
                    Err(refused),
                    "{id}: {}",
                    stowed.round
                );
            }
            // Beside a usual load and beside none, a kind has room for as many as are taken and no more.
            for load in [&usual, &none] {
                for kind in 0..kinds {
                    let room = load.room(kind, sheet);
                    assert!(load.with(kind, room, sheet).is_ok(), "{id}: {kind}");
                    assert!(load.with(kind, room + 1, sheet).is_err(), "{id}: {kind}");
                }
            }
            for others in [kinds - 1, kinds + 1] {
                assert_eq!(
                    ShellLoad::admit(vec![0; others], sheet),
                    Err(LoadFault::OtherKinds),
                    "{id}"
                );
            }
        }
    }
}
