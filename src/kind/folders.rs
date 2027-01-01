//! Which folders of `assets/` are tanks. The build script embeds each one's [`TEXTS`] by this
//! rule and the game checks the shipped tree by it, so both refuse the same folders.
//!
//! A tank's id is its folder's name, and each of its files is `<id><suffix>`. A folder is a tank's
//! when it directly holds a file with a suffix of [`MEMBERS`].

use std::path::{Path, PathBuf};

/// The sheet's suffix.
pub(crate) const SHEET: &str = ".tank.ron";
/// The livery's suffix.
pub(crate) const LIVERY: &str = ".livery.ron";
/// The words' suffix.
pub(crate) const WORDS: &str = ".words.ron";
/// The history's suffix.
pub(crate) const HISTORY: &str = ".history.ron";

/// The files every tank's folder holds, which the build embeds.
const TEXTS: [&str; 4] = [SHEET, LIVERY, WORDS, HISTORY];

/// The files only a tank's folder holds: its [`TEXTS`], the model the simulation reads, the
/// certificate that pairs the two models, and the drawing of its inside with what belongs to it.
const MEMBERS: [&str; 8] = [
    SHEET,
    LIVERY,
    WORDS,
    HISTORY,
    ".sim.glb",
    ".lod.json",
    ".inside.glb",
    ".inside.ron",
];

/// The file of tank `id` with `suffix`, under the asset root.
pub(crate) fn file(id: &str, suffix: &str) -> String {
    format!("{id}/{id}{suffix}")
}

/// A folder no tank can be read from.
#[derive(Debug)]
pub(crate) enum FolderFault {
    Unreadable {
        path: PathBuf,
        error: std::io::Error,
    },
    /// A tank file under another folder's id: a copied folder, whose tank would be two tanks' one id.
    OtherId { file: PathBuf, expected: String },
    /// A tank's folder without one of its [`TEXTS`].
    Missing { file: PathBuf },
}

impl FolderFault {
    /// The file or folder at fault.
    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Unreadable { path, .. } => path,
            Self::OtherId { file, .. } | Self::Missing { file } => file,
        }
    }
}

impl std::fmt::Display for FolderFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let path = self.path().display();
        match self {
            Self::Unreadable { error, .. } => write!(f, "{path} cannot be read: {error}"),
            Self::OtherId { expected, .. } => write!(
                f,
                "{path} carries another tank's id: a tank's id is its folder's name; rename the \
                 file {expected}, or move it to the folder of the tank it names"
            ),
            Self::Missing { .. } => write!(
                f,
                "{path} is missing: a tank's folder holds a sheet, a livery, its words and its \
                 history; add the file, or remove the folder"
            ),
        }
    }
}

/// The id of every tank folder directly under `assets`, in byte order.
pub(crate) fn tank_ids(assets: &Path) -> Result<Vec<String>, FolderFault> {
    let mut ids = Vec::new();
    for id in names(assets)? {
        let folder = assets.join(&id);
        let entry = std::fs::metadata(&folder).map_err(unreadable(&folder))?;
        if !entry.is_dir() {
            continue;
        }
        let mut held = Vec::new();
        for name in names(&folder)? {
            let Some(suffix) = MEMBERS.iter().find(|suffix| name.ends_with(**suffix)) else {
                continue;
            };
            let expected = format!("{id}{suffix}");
            if name != expected {
                return Err(FolderFault::OtherId {
                    file: folder.join(name),
                    expected,
                });
            }
            held.push(*suffix);
        }
        if held.is_empty() {
            continue;
        }
        if let Some(suffix) = TEXTS.iter().find(|suffix| !held.contains(suffix)) {
            let file = assets.join(file(&id, suffix));
            return Err(FolderFault::Missing { file });
        }
        ids.push(id);
    }
    Ok(ids)
}

/// The names in `directory`, in byte order. Dotfiles are a platform's folder metadata, not data.
fn names(directory: &Path) -> Result<Vec<String>, FolderFault> {
    let read = || -> std::io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in std::fs::read_dir(directory)? {
            let name = entry?.file_name().into_string().map_err(|name| {
                std::io::Error::other(format!("{} is not UTF-8", name.to_string_lossy()))
            })?;
            if !name.starts_with('.') {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    };
    read().map_err(unreadable(directory))
}

fn unreadable(path: &Path) -> impl FnOnce(std::io::Error) -> FolderFault {
    let path = path.to_owned();
    move |error| FolderFault::Unreadable { path, error }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `files` under a fresh asset root, and what the rule says of it.
    fn ids(case: &str, files: &[&str]) -> Result<Vec<String>, FolderFault> {
        let root =
            std::env::temp_dir().join(format!("overmatch-kinds-{case}-{}", std::process::id()));
        for file in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().expect("a file has a folder")).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let ids = tank_ids(&root);
        std::fs::remove_dir_all(&root).unwrap();
        ids
    }

    /// Every tank folder is found by its own files, in the order both peers number kinds by, and a
    /// folder of anything else is no tank: a mutant reading any folder with a glb, or looking for
    /// certificates below the folder, would refuse to start over a prop.
    #[test]
    fn a_tank_folder_is_one_that_directly_holds_a_tank_file() {
        let found = ids(
            "found",
            &[
                "b/b.tank.ron",
                "b/b.livery.ron",
                "b/b.words.ron",
                "b/b.history.ron",
                "b/b.sim.glb",
                "b/b.glb",
                "a/a.tank.ron",
                "a/a.livery.ron",
                "a/a.words.ron",
                "a/a.history.ron",
                "shells/shell.near.glb",
                "trees/oak/oak.lod.json",
                "readme.lod.json",
            ],
        );
        assert_eq!(found.unwrap(), ["a", "b"]);
    }

    /// Two folders cannot answer to one id: a copied folder still carries the first tank's file
    /// names, and is refused naming the file and its right name before either tank is read.
    #[test]
    fn a_copied_folder_carrying_the_first_tanks_id_is_refused() {
        let refused = ids(
            "copied",
            &[
                "a/a.tank.ron",
                "a/a.livery.ron",
                "a/a.words.ron",
                "a/a.history.ron",
                "a/a.sim.glb",
                "b/a.sim.glb",
                "b/a.tank.ron",
            ],
        )
        .expect_err("two folders state one id");
        assert!(refused.path().ends_with("b/a.sim.glb"), "{refused}");
        assert!(refused.to_string().contains("b.sim.glb"), "{refused}");
    }

    /// A model without one of its texts is a tank nobody described, can paint or can read about: it is refused naming the file to add, where ignoring the folder would ship a tank that is silently absent.
    #[test]
    fn a_tank_folder_without_one_of_its_texts_is_refused() {
        for (held, missing) in [
            (&["a/a.sim.glb", "a/a.lod.json"][..], "a/a.tank.ron"),
            (&["a/a.sim.glb", "a/a.tank.ron"], "a/a.livery.ron"),
            (&["a/a.tank.ron", "a/a.livery.ron"], "a/a.words.ron"),
            (
                &["a/a.tank.ron", "a/a.livery.ron", "a/a.words.ron"],
                "a/a.history.ron",
            ),
        ] {
            let refused = ids("bare", held).expect_err("the folder lacks a file");
            assert!(refused.path().ends_with(missing), "{refused}");
        }
    }

    /// An entry of the asset root that cannot be read stops the build and the game with its name: one
    /// read as "no tank" would ship without that tank.
    #[cfg(unix)]
    #[test]
    fn an_unreadable_entry_is_refused_by_name() {
        let root =
            std::env::temp_dir().join(format!("overmatch-kinds-link-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::os::unix::fs::symlink(root.join("gone"), root.join("a")).unwrap();
        let read = tank_ids(&root);
        std::fs::remove_dir_all(&root).unwrap();
        let refused = read.expect_err("the entry leads nowhere");
        assert!(
            matches!(&refused, FolderFault::Unreadable { path, .. } if path.ends_with("a")),
            "{refused}"
        );
    }
}
