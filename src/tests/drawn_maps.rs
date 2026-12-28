//! A map drawn by `scripts/map/build_map.py` answers to its drawing. The script records in the map's folder
//! what it read and what it wrote (`derived/made.json`, `scripts/map/land/folder.py`), and this gate holds
//! the tree to the record. A failure means the folder is older than what makes it, or that a merge took its
//! files from two sides: the ruts, the furrows and the straw then lie beside the painted road. Build the map
//! again.

use std::collections::BTreeMap;
use std::path::Path;

use crate::construction::construction_file;
use crate::construction::schema::ConstructionAsset;
use crate::geometry_lod::certificate::sha256_file;

/// Resolution: how far a footprint may differ from the recorded one and be the same, m: far over what
/// reading the file's decimals as f32 or f64 makes of them, and far under what moves a yard.
const SAME_M: f32 = 1e-4;

/// The script's record.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Made {
    /// The sha256 of the drawing and of each script, by its path in the repository.
    from: BTreeMap<String, String>,
    /// The ground that each construction on it covers, in its own frame, m: its least x and z, then its most.
    footprints_m: BTreeMap<String, [f32; 4]>,
    /// The sha256 of each file written, by its path in the map's folder.
    files: BTreeMap<String, String>,
}

/// What of the record of the map in `folder` does not hold, a line each: that it was made of `drawing`, a path
/// in the repository, among the rest.
fn changed(repo: &Path, folder: &Path, drawing: &str) -> Vec<String> {
    let record = folder.join("derived/made.json");
    let text = std::fs::read_to_string(&record)
        .unwrap_or_else(|err| panic!("{}: {err}", record.display()));
    let made: Made =
        serde_json::from_str(&text).unwrap_or_else(|err| panic!("{}: {err}", record.display()));
    let from = made.from.iter().map(|(name, was)| (repo.join(name), was));
    let files = made
        .files
        .iter()
        .map(|(name, was)| (folder.join(name), was));
    let mut changed: Vec<String> = from
        .chain(files)
        .filter(|(file, was)| !sha256_file(file).is_ok_and(|now| now == **was))
        .map(|(file, _)| file.display().to_string())
        .collect();
    if !made.from.contains_key(drawing) {
        changed.push(format!("{drawing}: the folder is made of another drawing"));
    }
    for (id, was) in &made.footprints_m {
        let file = construction_file(&repo.join("assets"), id);
        let text = std::fs::read_to_string(&file)
            .unwrap_or_else(|err| panic!("{}: {err}", file.display()));
        let asset = ConstructionAsset::from_ron(&text)
            .unwrap_or_else(|err| panic!("{}: {err}", file.display()));
        let points = asset.elements.iter().flat_map(|element| &element.hull);
        let none = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let now = points.fold(none, |[west, north, east, south], &[x, _, z]| {
            [west.min(x), north.min(z), east.max(x), south.max(z)]
        });
        if was
            .iter()
            .zip(now)
            .any(|(was, now)| (was - now).abs() > SAME_M)
        {
            changed.push(format!("{}: its footprint", file.display()));
        }
    }
    changed
}

/// Every drawing has its map, made of this drawing by these scripts, in one piece. Mutants: a road moved
/// in the drawing alone; one picture of an older build; a building baked wider; a copy of the drawing built
/// in its place.
#[test]
fn a_maps_folder_is_what_its_drawing_gives() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut drawings = 0;
    for entry in std::fs::read_dir(repo.join("scripts/map")).expect("the drawings are tracked") {
        let drawing = entry.expect("a readable directory entry").path();
        if drawing
            .extension()
            .is_none_or(|extension| extension != "toml")
        {
            continue;
        }
        drawings += 1;
        let map = drawing.file_stem().expect("a named entry").display();
        let changed = changed(
            repo,
            &repo.join(format!("assets/maps/{map}")),
            &format!("scripts/map/{map}.toml"),
        );
        assert!(
            changed.is_empty(),
            "changed since assets/maps/{map} was made:\n{}\nmake it again: uv run \
             scripts/map/build_map.py scripts/map/{map}.toml assets/maps/{map}",
            changed.join("\n"),
        );
    }
    assert!(drawings > 0, "no drawing in scripts/map");
}
