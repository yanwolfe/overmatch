//! The game's damage-model authoring data; game state and presentation only.
//!
//! Writes `$OUT_DIR/armaments_index.rs`: every round file (`assets/rounds/<key>.round.ron`), gun
//! file (`assets/guns/<key>.gun.ron`) and gunner's instrument (`assets/sights/<key>.ron`) as `(file
//! stem, include_str!(absolute path))`, one `&[(&str, &str)]` per directory in byte order of the stem
//! (`LC_ALL=C` order). The crate parses its registries from that index, so every table is embedded
//! and nothing is read from disk at run time.
//!
//! Also admits the game damage-model crew-line unit and fire-cue age from required sourced data,
//! writing their constant interfaces to `$OUT_DIR/ballistics_authored.rs`. Camera and UI styling
//! are admitted into `camera_authored.rs` and `ui_style_authored.rs` by the same build gate.
//!
//! A file in any of these directories that is not `<stem><suffix>` with a non-empty stem fails the build,
//! naming the file: a stray file there is an authoring slip, never an ignored one. Dotfiles are
//! skipped (a platform's folder metadata is not data).
//!
//! Writes `$OUT_DIR/tank_files.rs` in the same form: every tank folder's sheet
//! (`assets/<id>/<id>.tank.ron`), livery (`assets/<id>/<id>.livery.ron`), words
//! (`assets/<id>/<id>.words.ron`) and history (`assets/<id>/<id>.history.ron`) under its id. A folder no
//! tank can be read from fails the build (`src/kind/folders.rs`).
//!
//! Sets `OVERMATCH_FEATURES`, the build's enabled cargo features by name, sorted and
//! comma-separated, for the startup build line (`net::compatibility`).

#[path = "src/ballistics/authored.rs"]
mod authored;
#[path = "src/kind/folders.rs"]
mod folders;
#[path = "src/presentation_authored.rs"]
mod presentation_authored;
#[path = "src/provenance.rs"]
mod provenance;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// `(constant, directory relative to the manifest, file suffix)` per index.
const INDEXES: [(&str, &str, &str); 3] = [
    ("ROUND_FILES", "assets/rounds", ".round.ron"),
    ("GUN_FILES", "assets/guns", ".gun.ron"),
    ("SIGHT_FILES", "assets/sights", ".ron"),
];

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    println!("cargo:rerun-if-changed=build.rs");
    // `vars_os`: a variable that is not Unicode, which no feature name is, cannot panic the build.
    let mut features: Vec<String> = std::env::vars_os()
        .filter_map(|(key, _)| Some(key.to_str()?.strip_prefix("CARGO_FEATURE_")?.to_lowercase()))
        .collect();
    features.sort();
    println!("cargo:rustc-env=OVERMATCH_FEATURES={}", features.join(","));
    write_authored_data(&manifest, &out);
    let mut armaments = String::new();
    for (constant, directory, suffix) in INDEXES {
        let directory = manifest.join(directory);
        println!("cargo:rerun-if-changed={}", directory.display());
        armaments += &index(constant, entries(&directory, suffix));
    }
    write(&out.join("armaments_index.rs"), armaments);
    // Each file is watched, and no folder: cargo watches a directory to its leaves, so a texture
    // edit would recompile the crate. The game refuses a folder this build did not see.
    let assets = manifest.join("assets");
    let ids = folders::tank_ids(&assets).unwrap_or_else(|fault| panic!("{fault}"));
    let every = |suffix: &str| {
        (ids.iter())
            .map(|id| (id.clone(), assets.join(folders::file(id, suffix))))
            .collect()
    };
    let sheets = index("TANK_SHEETS", every(folders::SHEET));
    let liveries = index("TANK_LIVERIES", every(folders::LIVERY));
    let words = index("TANK_WORDS", every(folders::WORDS));
    let histories = index("TANK_HISTORIES", every(folders::HISTORY));
    let files = sheets + &liveries + &words + &histories;
    write(&out.join("tank_files.rs"), files);
}

/// `files` as the embedded index `constant`, each `(key, file text)`, rebuilt when one changes.
fn index(constant: &str, files: Vec<(String, PathBuf)>) -> String {
    let mut text = format!("pub(crate) const {constant}: &[(&str, &str)] = &[\n");
    for (key, path) in files {
        println!("cargo:rerun-if-changed={}", path.display());
        let path = path
            .to_str()
            .unwrap_or_else(|| panic!("{} is not UTF-8", path.display()));
        writeln!(text, "    ({key:?}, include_str!({path:?})),").unwrap();
    }
    text + "];\n"
}

fn write(target: &Path, text: String) {
    std::fs::write(target, text)
        .unwrap_or_else(|error| panic!("writing {}: {error}", target.display()));
}

/// Required authored scalars keep constant interfaces without handwritten copies of their values.
fn write_authored_data(manifest: &Path, out: &Path) {
    let read = |file: &str| {
        let path = manifest.join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("reading {}: {error}", path.display()))
    };
    let hp = authored::crew_line_unit(&read(authored::CREW_LINE_FILE))
        .unwrap_or_else(|error| panic!("{error}"));
    let age = authored::fire_cue_age(&read(authored::FIRE_CUES_FILE))
        .unwrap_or_else(|error| panic!("{error}"));
    let age_ns = age.as_nanos();
    for (name, text) in [
        (
            "ballistics_authored.rs",
            format!(
                "pub(super) const HP_PER_REFERENCE_MM: u64 = {hp};\npub(super) const STALE_FIRE_DURATION: std::time::Duration = std::time::Duration::from_nanos({age_ns});\n"
            ),
        ),
        (
            "camera_authored.rs",
            presentation_authored::camera_constants(&read(presentation_authored::CAMERA_FILE))
                .unwrap_or_else(|error| panic!("{error}")),
        ),
        (
            "ui_style_authored.rs",
            presentation_authored::style_constants(&read(presentation_authored::STYLE_FILE))
                .unwrap_or_else(|error| panic!("{error}")),
        ),
    ] {
        write(&out.join(name), text);
    }
}

/// Every `<stem><suffix>` file in `directory` as `(stem, absolute path)`, in byte order of the stem.
fn entries(directory: &Path, suffix: &str) -> Vec<(String, PathBuf)> {
    let listing = std::fs::read_dir(directory)
        .unwrap_or_else(|err| panic!("reading {}: {err}", directory.display()));
    let mut entries = Vec::new();
    for entry in listing {
        let entry = entry.unwrap_or_else(|err| panic!("reading {}: {err}", directory.display()));
        let name = entry.file_name();
        let name = name
            .to_str()
            .unwrap_or_else(|| panic!("{}: a file name that is not UTF-8", directory.display()));
        if name.starts_with('.') {
            continue;
        }
        let stem = name
            .strip_suffix(suffix)
            .filter(|stem| !stem.is_empty())
            .unwrap_or_else(|| {
                panic!(
                    "{}/{name}: every file here is `<key>{suffix}` — the stem is the key",
                    directory.display()
                )
            });
        entries.push((stem.to_owned(), entry.path()));
    }
    entries.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    entries
}
