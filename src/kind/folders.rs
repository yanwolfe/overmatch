//! Which folders of `assets/` are tanks. The build script embeds each one's sheet by this rule and
//! the game checks the shipped tree by it, so both refuse the same folders.
//!
//! A tank's id is its folder's name, and each of its files is `<id><suffix>`. A folder is a tank's
//! when it directly holds a file with a suffix of [`MEMBERS`].

use std::path::{Path, PathBuf};

/// The sheet's suffix.
pub(crate) const SHEET: &str = ".tank.ron";

/// The files only a tank's folder holds: its sheet, the model the simulation reads and the
/// certificate that pairs the two models.
const MEMBERS: [&str; 3] = [SHEET, ".sim.glb", ".lod.json"];

/// A folder no tank can be read from.
#[derive(Debug)]
pub(crate) enum FolderFault {
    Unreadable {
        directory: PathBuf,
        error: std::io::Error,
    },
    /// A tank file under another folder's id: a copied folder, whose tank would be two tanks' one id.
    OtherId {
        file: PathBuf,
        expected: String,
    },
    NoSheet {
        sheet: PathBuf,
    },
}

impl FolderFault {
    /// The file or folder at fault.
    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Unreadable { directory, .. } => directory,
            Self::OtherId { file, .. } => file,
            Self::NoSheet { sheet } => sheet,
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
            Self::NoSheet { .. } => write!(
                f,
                "{path} is missing: the folder holds a tank's files and no sheet; add the sheet, or \
                 remove the folder"
            ),
        }
    }
}

/// The id of every tank folder directly under `assets`, in byte order.
pub(crate) fn tank_ids(assets: &Path) -> Result<Vec<String>, FolderFault> {
    let mut ids = Vec::new();
    for id in names(assets)? {
        let folder = assets.join(&id);
        if !folder.is_dir() {
            continue;
        }
        let mut holds = false;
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
            holds = true;
        }
        if !holds {
            continue;
        }
        let sheet = folder.join(format!("{id}{SHEET}"));
        if !sheet.is_file() {
            return Err(FolderFault::NoSheet { sheet });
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
    read().map_err(|error| FolderFault::Unreadable {
        directory: directory.to_owned(),
        error,
    })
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
                "b/b.sim.glb",
                "b/b.glb",
                "a/a.tank.ron",
                "shell/shell.glb",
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
            &["a/a.tank.ron", "a/a.sim.glb", "b/a.tank.ron", "b/a.sim.glb"],
        )
        .expect_err("two folders state one id");
        assert!(refused.path().ends_with("b/a.sim.glb"), "{refused}");
        assert!(refused.to_string().contains("b.sim.glb"), "{refused}");
    }

    /// A model without a sheet is a tank nobody described: it is refused naming the sheet to add,
    /// where ignoring the folder would ship a tank that is silently absent.
    #[test]
    fn a_tank_folder_without_a_sheet_is_refused() {
        let refused =
            ids("bare", &["a/a.sim.glb", "a/a.lod.json"]).expect_err("the folder holds no sheet");
        assert!(refused.path().ends_with("a/a.tank.ron"), "{refused}");
    }
}
