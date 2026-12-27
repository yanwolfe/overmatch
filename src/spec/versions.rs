//! One tank's years. Its sheet (`assets/<tank>/<tank>.tank.ron`) states once what they share and, for
//! each thing that differs, its **fits**: the makes of it, each with the years that have it. [`read`]
//! joins them into one whole [`TankSpec`] a year, so no reader of a `TankSpec` knows there are others.
//! Every value is stated once for a year, by `shared` or by one fit: nothing overrides anything.
//! The design and what it rejected: `.agents/scratch/tank-versions-design-2026-12-26.md`.

use std::collections::{BTreeSet, HashMap};

use serde::Deserialize;

use super::{TankSpec, VolumeSpec, unique_volumes};
use crate::keyed_map::KeyedMap;

/// A tank's sheet as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TankSheet {
    /// The years a player can have it in, rising.
    versions: Vec<u16>,
    /// By the name of what differs; every year has exactly one fit of each.
    varies: KeyedMap<Vec<Fit>>,
    shared: TankSpec,
}

/// One make of something that differs. It states only what it has: `(years: [1944])` alone says that
/// year goes without the thing.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fit {
    years: Vec<u16>,
    /// Its top nodes in the model: each comes and goes with everything below it.
    #[serde(default)]
    parts: Vec<String>,
    /// Added to [`TankSpec::volumes`].
    #[serde(default, deserialize_with = "unique_volumes")]
    volumes: HashMap<String, VolumeSpec>,
}

/// One year of a tank, whole.
#[derive(Clone)]
pub(crate) struct Version {
    pub year: u16,
    pub spec: TankSpec,
    pub parts: Parts,
}

/// The top nodes of a tank's fits, split by one year. A node of the model under none of them is in
/// every year.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Parts {
    pub has: BTreeSet<String>,
    /// Another year's: this one has neither the node nor anything below it.
    pub lacks: BTreeSet<String>,
}

/// The years `text` declares, rising: at least one. Refused with the row, the year or the entry that
/// is wrong.
pub(crate) fn read(text: &str) -> Result<Vec<Version>, String> {
    let sheet: TankSheet = ron::de::from_str(text).map_err(|error| error.to_string())?;
    rising("versions", &sheet.versions)?;
    let mut parts = BTreeSet::new();
    for (row, fits) in &sheet.varies.0 {
        for fit in fits {
            rising(&format!("varies[{row:?}].years"), &fit.years)?;
            if let Some(year) = (fit.years.iter()).find(|year| !sheet.versions.contains(year)) {
                return Err(format!("varies[{row:?}]: {year} is not in `versions`"));
            }
            if let Some(part) = (fit.parts.iter()).find(|&part| !parts.insert(part.clone())) {
                return Err(format!(
                    "varies: the part {part:?} is named twice; give one fit all the years that have it"
                ));
            }
        }
    }
    (sheet.versions.iter())
        .map(|&year| sheet.version(year, &parts))
        .collect()
}

impl TankSheet {
    /// `shared` with the fits of `year`; `parts` are every fit's.
    fn version(&self, year: u16, parts: &BTreeSet<String>) -> Result<Version, String> {
        let mut spec = self.shared.clone();
        let mut has = BTreeSet::new();
        for (row, fits) in &self.varies.0 {
            let of_year: Vec<&Fit> = (fits.iter())
                .filter(|fit| fit.years.contains(&year))
                .collect();
            let [fit] = of_year[..] else {
                return Err(format!(
                    "varies[{row:?}]: {} fits list {year}; exactly one must, and one that states \
                     nothing else says the year goes without",
                    of_year.len()
                ));
            };
            has.extend(fit.parts.iter().cloned());
            for (node, volume) in &fit.volumes {
                if (spec.volumes.insert(node.clone(), volume.clone())).is_some() {
                    return Err(format!(
                        "volumes[{node:?}] is stated twice for {year}: by `shared` and a fit, or by \
                         two fits"
                    ));
                }
            }
        }
        let lacks = parts.difference(&has).cloned().collect();
        let parts = Parts { has, lacks };
        Ok(Version { year, spec, parts })
    }
}

fn rising(field: &str, years: &[u16]) -> Result<(), String> {
    if !years.is_empty() && years.is_sorted_by(|earlier, later| earlier < later) {
        return Ok(());
    }
    Err(format!(
        "{field}: list at least one year, each later than the last"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FIXTURE DATA: a tank of two years whose lid differs and whose box the first year does
    /// without.
    const VARIES: &str = r#"{
        "Lid": [
            (years: [1], parts: ["Lid_Split"], volumes: {"Lid_Front": (main: true), "Lid_Rear": (main: true)}),
            (years: [2], parts: ["Lid_Whole"], volumes: {"Lid_Plate": (main: true)}),
        ],
        "Box": [(years: [1]), (years: [2], parts: ["Box"])],
    }"#;

    /// `versions` and `varies` over the mutation battery's sheet.
    fn sheet(versions: &str, varies: &str) -> String {
        let shared = (crate::spec::tests::FIXTURE_RON)
            .strip_prefix("#![enable(implicit_some)]\nTankSpec")
            .expect("the fixture opens with its extension and its type");
        format!(
            "#![enable(implicit_some)]\nTankSheet(versions: {versions}, varies: {varies}, \
             shared: {shared})"
        )
    }

    /// Each year is `shared` and its own fits, and nothing of another year's: the server builds no
    /// part a year lacks, and a round meets no plate of it. A mutant that adds every fit, takes the
    /// first, or lists a year's own parts among those it lacks fails here.
    #[test]
    fn a_year_has_its_own_fits_and_no_other() {
        let years = read(&sheet("[1, 2]", VARIES)).unwrap();
        let named = |names: &[&str]| -> BTreeSet<String> {
            names.iter().map(|name| (*name).to_owned()).collect()
        };
        let shared: TankSpec = ron::de::from_str(crate::spec::tests::FIXTURE_RON).unwrap();
        let told: Vec<_> = (years.iter())
            .map(|version| {
                let plates: BTreeSet<String> = (version.spec.volumes.keys())
                    .filter(|node| !shared.volumes.contains_key(*node))
                    .cloned()
                    .collect();
                (version.year, plates, version.parts.clone())
            })
            .collect();
        let parts = |has, lacks| Parts {
            has: named(has),
            lacks: named(lacks),
        };
        assert_eq!(
            told,
            [
                (
                    1,
                    named(&["Lid_Front", "Lid_Rear"]),
                    parts(&["Lid_Split"], &["Lid_Whole", "Box"])
                ),
                (
                    2,
                    named(&["Lid_Plate"]),
                    parts(&["Lid_Whole", "Box"], &["Lid_Split"])
                ),
            ]
        );
        for version in &years {
            assert!((shared.volumes.keys()).all(|node| version.spec.volumes.contains_key(node)));
        }
    }

    /// A sheet that leaves a year without a make of something, gives it two, or states a value twice
    /// stops the build and the start of the game, naming the row, the year or the entry. Whoever
    /// writes the sheet relies on it: a second statement would win unseen.
    #[test]
    fn a_sheet_that_does_not_give_each_year_one_of_each_is_refused() {
        let lid = |fits: &str| format!("{{\"Lid\": [{fits}]}}");
        let plate = "volumes: {\"Lid_Plate\": (main: true)}";
        let cases = [
            ("[]", "{}".to_owned(), "versions"),
            ("[2, 1]", "{}".to_owned(), "versions"),
            ("[1, 1]", "{}".to_owned(), "versions"),
            (
                "[1, 2]",
                lid("(years: [1, 2]), (years: [2])"),
                "2 fits list 2",
            ),
            ("[1, 2]", lid("(years: [1])"), "0 fits list 2"),
            ("[1]", lid("(years: [1]), (years: [])"), "Lid"),
            ("[1]", lid("(years: [1, 3])"), "3 is not in"),
            (
                "[1, 2]",
                lid("(years: [1], parts: [\"A\"]), (years: [2], parts: [\"A\"])"),
                "\"A\" is named twice",
            ),
            (
                "[1]",
                lid("(years: [1], volumes: {\"Hull_Plate\": (main: true)})"),
                "volumes[\"Hull_Plate\"] is stated twice for 1",
            ),
            (
                "[1]",
                format!("{{\"Lid\": [(years: [1], {plate})], \"Roof\": [(years: [1], {plate})]}}"),
                "volumes[\"Lid_Plate\"] is stated twice for 1",
            ),
            (
                "[1]",
                "{\"Lid\": [(years: [1])], \"Lid\": [(years: [1])]}".to_owned(),
                "\"Lid\" is declared twice",
            ),
        ];
        for (versions, varies, told) in cases {
            let Err(fault) = read(&sheet(versions, &varies)) else {
                panic!("{versions} {varies} is let through");
            };
            assert!(fault.contains(told), "{varies}: {fault}");
        }
    }
}
