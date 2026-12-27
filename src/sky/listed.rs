//! The skies a map lists (`skies.ron` in its folder), and which of them a Battle is fought under. Both
//! sides of a match read the names and the map's digest covers them, so a turn means one sky to all of
//! them; how a sky looks is the client's alone ([`super::Sky`]).

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::dev_capture::plan::{self, PlanError};

static NAMES: LazyLock<Names> = LazyLock::new(|| read(&crate::assets::asset_root()).1);

/// The names of the selected map's skies, in turn order.
pub(super) fn names() -> &'static [String] {
    &NAMES.0
}

/// The selected map's list of skies.
pub(crate) fn path(root: &Path) -> PathBuf {
    crate::map::map_dir(root).join("skies.ron")
}

/// The selected map's list under `root`, its text and the names in it; a file that is missing or refused
/// panics naming itself. The map's digest folds the text this returns.
pub(crate) fn read(root: &Path) -> (String, Names) {
    let path = path(root);
    let file = path.display();
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("map: {file}: {error}; restore the map's list of skies"));
    let names =
        Names::parse(&file.to_string(), &text).unwrap_or_else(|error| panic!("map: {error}"));
    (text, names)
}

/// One or more names, each a file's and none twice.
#[derive(Debug)]
pub(crate) struct Names(Vec<String>);

impl Names {
    fn parse(file: &str, text: &str) -> Result<Self, String> {
        let names: Vec<String> =
            ron::de::from_str(text).map_err(|error| format!("{file}: {error}"))?;
        if names.is_empty() {
            return Err(format!("{file}: no sky is listed; name at least one"));
        }
        for (place, name) in names.iter().enumerate() {
            let plain = |c: char| c.is_ascii_alphanumeric() || c == '_';
            if name.is_empty() || !name.chars().all(plain) {
                return Err(format!(
                    "{file}: [{place}]: {name:?} is no plain file name; name a file of view/sky/ by \
                     letters, digits and _, without its .ron"
                ));
            }
            if names[..place].contains(name) {
                return Err(format!(
                    "{file}: [{place}]: {name:?} is listed twice; keep one"
                ));
            }
        }
        Ok(Self(names))
    }
}

/// Which of its map's skies a Battle is fought under: how far into the list, counted round and round, so
/// every number a peer can send is one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SkyTurn(u32);

impl SkyTurn {
    /// The first sky listed.
    pub(crate) const FIRST: Self = Self(0);

    /// What a server fights its first Battle under: drawn by lot, unless a capture plan asks for one.
    pub(crate) fn drawn() -> Self {
        Self::asked().unwrap_or_else(|| {
            let lot = RandomState::new().hash_one("the first Battle's sky");
            Self((lot % names().len() as u64) as u32)
        })
    }

    /// The sky a capture plan names (`scene.sky`), if there is a plan and it names one.
    pub(super) fn asked() -> Option<Self> {
        let name = plan::plan()?.scene.sky.as_ref()?;
        let place = names().iter().position(|listed| listed == name);
        let Some(place) = place else {
            plan::refuse(PlanError::Field(format!(
                "scene.sky: {name:?} is none of this map's skies; name one of {:?}",
                names()
            )))
        };
        Some(Self(place as u32))
    }

    /// The next Battle's.
    pub(crate) fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }

    /// Its place in [`names`].
    pub(super) fn place(self) -> usize {
        self.0 as usize % names().len()
    }

    pub(crate) fn name(self) -> &'static str {
        &names()[self.place()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list that cannot give every Battle its sky is refused by both sides before play, naming the file
    /// and the repair. Whoever adds a sky relies on it. Mutants: an empty list, which has no turn; a name
    /// that leads out of the folder; two turns of one sky, which two matches running would share.
    #[test]
    fn a_list_that_gives_no_sky_is_refused() {
        for (text, fix) in [
            ("[]", "name at least one"),
            (r#"["noon", "../noon"]"#, "plain file name"),
            (r#"[""]"#, "plain file name"),
            (r#"["noon", "dusk", "noon"]"#, "listed twice"),
            ("(", "skies.ron"),
        ] {
            let error = Names::parse("map/skies.ron", text).unwrap_err();
            assert!(
                error.starts_with("map/skies.ron: ") && error.contains(fix),
                "{error}"
            );
        }
    }
}
