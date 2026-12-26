//! Guard: outside the files listed here, no shipped code names a steering mechanism or a mechanism's
//! own turn. A branch on one would be driving written for a kind of tank. It reads names alone: a
//! branch on what one mechanism's order carries is a reviewer's to find.
//!
//! Only code is scanned: comments are stripped, and a file is read up to its test module.

use std::path::Path;

use super::flow_boundary::{collect_rs_files, names, strip_comments};

/// The mechanisms, and the turns a display would tell them apart by.
const MECHANISMS: &[&str] = &[
    "Geared",
    "ClutchBrake",
    "Turn::Radius",
    "Turn::Ungeared",
    "Turn::Held",
];

/// The steering files, and the test files and fixtures that build one of each, this list among them.
const CHOOSERS: &[&str] = &[
    "src/bake/fixture.rs",
    "src/headless_test.rs",
    "src/net/tank_wire/tests.rs",
    "src/tests/steering_boundary.rs",
    "src/track/drive_fixture.rs",
    "src/track/transmission/steering.rs",
    "src/track/transmission/steering/clutch_brake.rs",
    "src/track/transmission/steering/geared.rs",
    "src/track/transmission/tests.rs",
];

/// A further mechanism relies on it to leave the Driver, the drivetrain's solve and every display as
/// they are. Mutant: a `match` on the mechanism in the Driver.
#[test]
fn no_steering_mechanism_is_named_outside_its_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    collect_rs_files(&root.join("src"), &mut files);
    let mut choosers = 0;
    let mut leaks = Vec::new();
    for path in files {
        let source = std::fs::read_to_string(&path).expect("readable source");
        let shipped = source.split("\n#[cfg(test)]\nmod tests {").next();
        let code = strip_comments(shipped.expect("a split has a first part"));
        let named: Vec<_> = (MECHANISMS.iter())
            .filter(|mechanism| names(&code, mechanism))
            .collect();
        if named.is_empty() {
            continue;
        }
        if CHOOSERS.iter().any(|chooser| path == root.join(chooser)) {
            choosers += 1;
        } else {
            leaks.push(format!("{}: {named:?}", path.display()));
        }
    }
    assert_eq!(choosers, CHOOSERS.len(), "a listed file names none");
    assert!(
        leaks.is_empty(),
        "steering leaks into code that should read its order:\n{}",
        leaks.join("\n")
    );
}
