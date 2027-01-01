//! The HP pools every tank shares, read from `assets/ballistics/box_classes.ron`: a crew station's
//! ([`BoxClasses::crew_hp`]), which the tank file parse fills in and refuses to read from a tank
//! file (`src/spec.rs`), and a stowed shell's ([`BoxClasses::shell_hp`]). Every other pool is the
//! plain `hp` its tank file authors, and nothing here derives one. Design doc §6.

use serde::Deserialize;

use crate::provenance::Sourced;

/// The shipped file, embedded so it is read while the app is built (ADR-0014: built from data,
/// synchronously).
const BOX_CLASSES_RON: &str = include_str!("../../assets/ballistics/box_classes.ron");

/// The file as authored: every value with its provenance ([`crate::provenance`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClassFile {
    crew_hp: Sourced<u32>,
    shell_hp: Sourced<u32>,
}

/// The shared pools, validated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BoxClasses {
    crew_hp: u32,
    shell_hp: u32,
}

impl BoxClasses {
    /// Parse and validate a class file, refusing a pool of zero (a box with no pool) or past
    /// [`crate::ballistics::MAX_POOL_POINTS`] (one no pool holds).
    pub(crate) fn from_ron(text: &str) -> Result<Self, String> {
        let file: ClassFile = ron::de::from_str(text).map_err(|err| err.to_string())?;
        let pool = |field: &str, Sourced(points): Sourced<u32>| {
            let most = crate::ballistics::MAX_POOL_POINTS;
            (1..=most)
                .contains(&points)
                .then_some(points)
                .ok_or_else(|| format!("{field} must be from 1 to {most} (got {points})"))
        };
        Ok(Self {
            crew_hp: pool("crew_hp", file.crew_hp)?,
            shell_hp: pool("shell_hp", file.shell_hp)?,
        })
    }

    fn from_shipped_ron(text: &str) -> Result<Self, String> {
        crate::provenance::shipped("assets/ballistics/box_classes.ron", || Self::from_ron(text))
    }

    /// The shipped file, parsed once. Panics on a malformed file: a broken authored contract is a
    /// build defect. [`super::sim_plugin`] calls this while the app is built.
    pub(crate) fn shipped() -> &'static Self {
        static CLASSES: std::sync::LazyLock<BoxClasses> = std::sync::LazyLock::new(|| {
            BoxClasses::from_shipped_ron(BOX_CLASSES_RON).unwrap_or_else(|err| {
                panic!("box classes: embedded box_classes.ron is unusable: {err}")
            })
        });
        &CLASSES
    }

    /// The HP pool of every crew station of every tank, in whole HP points.
    pub(crate) fn crew_hp(&self) -> u32 {
        self.crew_hp
    }

    /// The HP pool of a shell lying in a rack, in whole HP points.
    pub(crate) fn shell_hp(&self) -> u32 {
        self.shell_hp
    }

    /// The smaller of the two pools: what a cone's direction is bound by
    /// ([`super::spall_cone::ConeLaw`]).
    pub(crate) fn smallest(&self) -> u32 {
        self.crew_hp.min(self.shell_hp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's damage model: CI must refuse Fixture in the embedded crew pool just as the
    /// app does. The real loader error must locate the field and name the file and repair.
    #[test]
    fn shipped_fixture_is_refused_in_the_test_build() {
        let text = BOX_CLASSES_RON.replacen("Unit(", "Fixture(", 1);
        let error = BoxClasses::from_shipped_ron(&text)
            .expect_err("shipped data must refuse Fixture even under cfg(test)");
        assert!(
            error.contains("assets/ballistics/box_classes.ron"),
            "{error}"
        );
        assert!(error.contains("Fixture provenance is test-only"), "{error}");
        assert!(error.contains("replace this field's label"), "{error}");
    }

    /// A fixture file: a crew pool of 30 HP, a shell's of 7, then `rest`.
    fn file(rest: &str) -> String {
        format!(r#"(crew_hp: (30, Fixture("fixture")), shell_hp: (7, Fixture("fixture")){rest})"#)
    }

    /// A value authored without its provenance, an unknown entry (a retired per-m² class or crew
    /// face among them), a zero pool or one no pool holds is refused at parse, naming what is
    /// wrong. A pool or a face read from this file again, a box left with no pool, or one
    /// saturated silently, fails here.
    #[test]
    fn a_malformed_class_file_is_refused() {
        let classes = BoxClasses::from_ron(&file("")).expect("a sourced file parses");
        assert_eq!((classes.crew_hp(), classes.shell_hp()), (30, 7));
        let error = BoxClasses::from_ron("(crew_hp: 30)").expect_err("a bare value is refused");
        assert!(error.contains("provenance"), "{error}");
        for retired in [
            r#", crew_face_m2: (0.2, Fixture("fixture"))"#,
            r#", ammo: (150, Fixture("fixture"))"#,
            r#", hard: (300, Fixture("fixture"))"#,
        ] {
            assert!(BoxClasses::from_ron(&file(retired)).is_err(), "{retired}");
        }
        let past = crate::ballistics::MAX_POOL_POINTS + 1;
        for (pool, named) in [("30", "crew_hp"), ("7", "shell_hp")] {
            for points in [0, past] {
                let edited = file("").replacen(&format!("({pool}"), &format!("({points}"), 1);
                let error = BoxClasses::from_ron(&edited).expect_err("no pool holds that");
                assert!(error.contains(named), "{error}");
            }
        }
    }
}
