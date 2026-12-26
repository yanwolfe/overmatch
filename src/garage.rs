//! The tank a player brings to a match: their choice, the client's alone until it connects.

use bevy::prelude::*;

use crate::battle_mode::Lineup;
use crate::kind::Kind;

#[derive(Resource)]
pub(crate) struct Garage {
    tank: Kind,
}

impl Garage {
    /// The tank a scripted client brings: the one its script names by folder, so a run says what it
    /// drove.
    pub(crate) fn stated(id: Option<&str>, lineup: &Lineup) -> Result<Self, NotFielded> {
        fielded(id, lineup).map(Self::of)
    }

    pub(crate) fn of(tank: Kind) -> Self {
        Self { tank }
    }

    pub(crate) fn tank(&self) -> &Kind {
        &self.tank
    }
}

/// The lineup's tank in the folder `id`.
fn fielded(id: Option<&str>, lineup: &Lineup) -> Result<Kind, NotFielded> {
    (lineup.kinds())
        .find(|kind| Some(kind.id()) == id)
        .map(Kind::share)
        .ok_or_else(|| NotFielded {
            named: id.map(str::to_owned),
            lineup: lineup.kinds().map(|kind| kind.id().to_owned()).collect(),
        })
}

/// No tank was named, or one the lineup does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NotFielded {
    named: Option<String>,
    lineup: Vec<String>,
}

impl std::fmt::Display for NotFielded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.named {
            Some(id) => write!(f, "tank: {id:?} is not in the lineup")?,
            None => f.write_str("tank: missing")?,
        }
        write!(f, "; name one of {}", self.lineup.join(", "))
    }
}
impl std::error::Error for NotFielded {}
