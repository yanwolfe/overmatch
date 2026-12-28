//! A tank's words (`assets/<tank>/<tank>.words.ron`), one text for all its years: what a player reads of
//! its parts. Client and server need not hold them alike, so [`super::content_digest`] leaves them out.

use std::collections::BTreeSet;

use serde::Deserialize;

use super::Kind;
use crate::keyed_map::KeyedMap;
use crate::spec::VolumeSpec;
use crate::substances::SubstanceRegistry;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Words {
    /// What a main plate is called, by its node.
    plates: KeyedMap<String>,
}

impl Words {
    /// Refuses a name the game's font cannot draw.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let words: Self = ron::de::from_str(text).map_err(|err| err.to_string())?;
        for (node, name) in &words.plates.0 {
            if crate::ui_font::drawable(name).as_deref() != Some(name.as_str()) {
                return Err(format!(
                    "plates[{node:?}]: {name:?} has letters the game's font lacks"
                ));
            }
        }
        Ok(words)
    }

    /// The name of the main plate `node` of a tank that carries these.
    pub(crate) fn plate(&self, node: &str) -> &str {
        (self.plates.0.get(node)).expect("`fit` refuses a tank with a main plate that has no name")
    }

    /// Refuses a main plate of `years`, all of one tank, that has no name or is of a steel without a
    /// word in `substances`, and a name of no such plate.
    pub(super) fn fit(&self, years: &[Kind], substances: &SubstanceRegistry) -> Result<(), String> {
        let mut plates = BTreeSet::new();
        for kind in years {
            let geometry = kind.body().geometry();
            let main = (kind.sheet().volumes.iter())
                .filter(|(_, volume)| matches!(volume, VolumeSpec::MainArmour));
            for (node, _) in main {
                if !plates.insert(node.as_str()) {
                    continue;
                }
                if !self.plates.0.contains_key(node) {
                    return Err(format!("plates: no name for the main plate {node:?}"));
                }
                let worn = &geometry.nodes[geometry.by_name[node]].primitives;
                for steel in worn.iter().filter_map(|part| part.substance.as_ref()) {
                    if substances.word(&steel.name).is_none() {
                        let steel = &steel.name;
                        return Err(format!(
                            "the main plate {node:?} is of {steel}, which has no `word` in \
                             assets/materials/materials.ron"
                        ));
                    }
                }
            }
        }
        match (self.plates.0.keys()).find(|node| !plates.contains(node.as_str())) {
            Some(node) => Err(format!("plates[{node:?}]: no year has such a main plate")),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plate a player can point at has a name, in letters the font has, and no name outlives its
    /// plate. Without it the armour view stops the game as the mouse reaches the plate, or a renamed
    /// node keeps a name nobody sees. Mutants: `fit` that skips a side of the comparison, or a steel's
    /// word.
    #[test]
    fn every_main_plate_has_a_name_and_every_name_a_plate() {
        let kind = crate::kind::fixture();
        let substances = SubstanceRegistry::shipped();
        let years: Vec<Kind> = (super::super::shipped().0.iter())
            .filter(|other| other.id().tank == kind.id().tank)
            .map(Kind::share)
            .collect();
        let named = |plates: &[(&str, &str)]| {
            let plates: String = (plates.iter())
                .map(|(node, name)| format!("{node:?}: {name:?},"))
                .collect();
            Words::parse(&format!("(plates: {{{plates}}})"))
        };
        let every: Vec<(&str, &str)> = (kind.words().plates.0.iter())
            .map(|(node, name)| (node.as_str(), name.as_str()))
            .collect();
        named(&every).unwrap().fit(&years, &substances).unwrap();

        let (first, rest) = every.split_first().expect("the fixture has main plates");
        let refused = named(rest).unwrap().fit(&years, &substances).unwrap_err();
        assert!(refused.contains(first.0), "{refused}");
        let more = [&every[..], &[("No_Such_Plate", "Plate")]].concat();
        let refused = named(&more).unwrap().fit(&years, &substances).unwrap_err();
        assert!(refused.contains("No_Such_Plate"), "{refused}");

        // Fixture: the shipped steels, none of which says what a player reads.
        let silent: String = (include_str!("../../assets/materials/materials.ron").lines())
            .filter(|line| !line.trim_start().starts_with("word:"))
            .flat_map(|line| [line, "\n"])
            .collect();
        let silent = SubstanceRegistry::from_ron(&silent).unwrap();
        let refused = named(&every).unwrap().fit(&years, &silent).unwrap_err();
        assert!(refused.contains("materials.ron"), "{refused}");
        assert!(named(&[("Plate", "\u{888}")]).is_err());
    }
}
