//! The Garage: the start screen's room, and the tank a player brings to a match, which stands in it.
//!
//! The pick ([`Garage`]) is the client's alone until it connects, kept between runs in [`FILE`]. The
//! room ([`plugin`]) is the view of it on a client with a window: [`building`] stands the walls and
//! the yard before the doors, [`room`] lights the lamps, [`stand`] sets the picked tank down,
//! [`shade`] darkens the floor under it, [`eye`] looks at it and walks, and [`curve`] makes the
//! screen's colours of what it sees. The screen's controls are the matchmaker's (`net::matchmaking`).
//! The design: `.agents/scratch/garage-room-2026-12-26.md`.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::battle_mode::Lineup;
use crate::kind::Kind;

mod building;
mod curve;
mod eye;
mod room;
#[cfg(test)]
mod room_tests;
mod shade;
mod stand;
mod yard;

pub(crate) use eye::{Eye, drag};
#[cfg(test)]
pub(crate) use yard::{RainMaterial, YardMaterial};

/// The player's file, in the settings directory. It names the tank by folder, since a
/// [`Kind::place`] moves when a folder is added.
pub(crate) const FILE: &str = "garage.ron";

const NOT_FIELDED: &str = "Your saved tank is not in this version.";
const UNREADABLE: &str = "Your saved tank could not be read.";

/// The room, for [`Flow::Lobby`](crate::flow::Flow). Mounted beside `kind::look::plugin`, whose looks
/// the stand shows, by the matchmaking client alone: a direct client's own screen covers the window
/// there (`net::client::install_direct_connect_screen`).
pub(crate) fn plugin(app: &mut App) {
    crate::flow::require(app, "garage");
    app.add_plugins((
        room::plugin,
        building::plugin,
        curve::plugin,
        eye::plugin,
        stand::plugin,
        shade::plugin,
    ));
}

/// A field this build does not know is skipped, so a newer build's file still names its tank.
#[derive(Serialize, Deserialize)]
struct Written {
    tank: String,
}

/// Holds a tank of the app's [`Lineup`].
#[derive(Resource)]
pub(crate) struct Garage {
    tank: Kind,
    /// Where a pick is kept; `None` for a scripted client and without a settings directory.
    file: Option<PathBuf>,
    notice: Option<&'static str>,
}

/// To the tank before or after in the lineup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Previous,
    Next,
}

impl Garage {
    /// The player's last pick, or the lineup's first for a new player. A player whose file cannot be
    /// used gets the first too: they read why ([`Garage::notice`]), and the file stays as it is
    /// until their next pick.
    pub(crate) fn kept(file: Option<PathBuf>, lineup: &Lineup) -> Self {
        let last = file.as_deref().map(|file| (file, last_pick(file, lineup)));
        let (last, notice) = match last {
            None => (None, None),
            Some((_, Ok(last))) => (last, None),
            Some((file, Err(fault))) => {
                warn!("garage: {} is not used: {fault}", file.display());
                (None, Some(fault.notice()))
            }
        };
        Self {
            tank: last.unwrap_or_else(|| lineup.deal(0).share()),
            file,
            notice,
        }
    }

    /// The tank a scripted client brings: the one its script names by folder, so a run says what it
    /// drove.
    pub(crate) fn stated(id: Option<&str>, lineup: &Lineup) -> Result<Self, NotFielded> {
        fielded(id, lineup).map(Self::of)
    }

    pub(crate) fn of(tank: Kind) -> Self {
        Self {
            tank,
            file: None,
            notice: None,
        }
    }

    pub(crate) fn tank(&self) -> &Kind {
        &self.tank
    }

    /// Why the player's saved tank is not the one they bring, until they pick. The start screen shows
    /// it; a client on a direct link passes that screen by, and its player reads it in the log.
    pub(crate) fn notice(&self) -> Option<&'static str> {
        self.notice
    }

    /// [`pick`](Self::pick) the next tank `step`'s way, past the lineup's end from its other end.
    pub(crate) fn step(&mut self, step: Step, lineup: &Lineup) {
        let kinds: Vec<&Kind> = lineup.kinds().collect();
        let held = kinds
            .iter()
            .position(|kind| kind.id() == self.tank.id())
            .expect("a garage holds a tank of the lineup");
        let ahead = match step {
            Step::Previous => kinds.len() - 1,
            Step::Next => 1,
        };
        self.pick(kinds[(held + ahead) % kinds.len()]);
    }

    /// Bring `tank`, one of the lineup's, and keep it.
    pub(crate) fn pick(&mut self, tank: &Kind) {
        self.tank = tank.share();
        self.notice = None;
        let written = Written {
            tank: self.tank.id().to_owned(),
        };
        if let Err(error) = crate::settings::save(self.file.as_deref(), &written) {
            warn!(
                "garage: {} is picked for this run alone: {error}",
                written.tank
            );
        }
    }
}

/// The tank `file` names; `None` for a new player, who has none.
fn last_pick(file: &Path, lineup: &Lineup) -> Result<Option<Kind>, KeptFault> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(KeptFault::Read(error)),
    };
    let Written { tank } = ron::de::from_str(&text).map_err(KeptFault::Parse)?;
    fielded(Some(&tank), lineup)
        .map(Some)
        .map_err(KeptFault::NotFielded)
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

/// Why the player's file gives no tank.
#[derive(Debug)]
enum KeptFault {
    Read(std::io::Error),
    Parse(ron::error::SpannedError),
    NotFielded(NotFielded),
}

impl KeptFault {
    /// What the player reads.
    fn notice(&self) -> &'static str {
        match self {
            Self::Read(_) | Self::Parse(_) => UNREADABLE,
            Self::NotFielded(_) => NOT_FIELDED,
        }
    }
}

impl std::fmt::Display for KeptFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => error.fmt(f),
            Self::Parse(error) => error.fmt(f),
            Self::NotFielded(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for KeptFault {}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ScratchDir;

    /// A player can reach every tank, and starts the next run in the one they left. An arrow that
    /// stuck or skipped would hide a tank; a pick that was not saved would be lost with the run.
    #[test]
    fn the_arrows_reach_every_kind_and_the_next_start_brings_the_last_pick() {
        let scratch = ScratchDir::new("garage-pick");
        let file = Some(scratch.dir.join(FILE));
        let lineup = Lineup::of_every_shipped_kind();
        let ids: Vec<&str> = lineup.kinds().map(Kind::id).collect();
        let mut garage = Garage::kept(file.clone(), &lineup);
        assert_eq!((garage.tank().id(), garage.notice()), (ids[0], None));
        for id in ids.iter().cycle().skip(1).take(ids.len()) {
            garage.step(Step::Next, &lineup);
            assert_eq!(garage.tank().id(), *id);
            let next_start = Garage::kept(file.clone(), &lineup);
            assert_eq!((next_start.tank().id(), next_start.notice()), (*id, None));
        }
        for id in ids.iter().rev() {
            garage.step(Step::Previous, &lineup);
            assert_eq!(garage.tank().id(), *id);
        }
    }

    /// A player whose file cannot be used still starts, reads why, and loses nothing until they
    /// pick. A start that stopped, said nothing or wrote over the file would break one of the three.
    /// Fixtures: a tank of no folder, a file cut short, a file that names none.
    #[test]
    fn a_file_that_cannot_be_used_is_said_and_left_until_the_next_pick() {
        let lineup = Lineup::of_every_shipped_kind();
        for (nth, (written, notice)) in [
            ("(tank: \"no_such_tank\")", NOT_FIELDED),
            ("(tank: ", UNREADABLE),
            ("()", UNREADABLE),
        ]
        .into_iter()
        .enumerate()
        {
            let scratch = ScratchDir::new(&format!("garage-fault-{nth}"));
            std::fs::create_dir_all(&scratch.dir).unwrap();
            let file = scratch.dir.join(FILE);
            std::fs::write(&file, written).unwrap();
            let mut garage = Garage::kept(Some(file.clone()), &lineup);
            assert_eq!(garage.tank().id(), lineup.deal(0).id(), "{written}");
            assert_eq!(garage.notice(), Some(notice), "{written}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
            garage.step(Step::Next, &lineup);
            assert_eq!(garage.notice(), None, "{written}");
            let next_start = Garage::kept(Some(file), &lineup);
            assert_eq!(next_start.tank().id(), garage.tank().id());
        }
    }
}
