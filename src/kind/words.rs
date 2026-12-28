//! What a player reads of a tank's parts (`assets/<tank>/<tank>.words.ron`, one text for all its years) and
//! of steels (`assets/materials/words.ron`). The client shows them; the server reads them as the first gate
//! that can refuse a fault. Neither is in a digest of `net::compatibility`: no word is part of the game's
//! rules.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use serde::Deserialize;

use super::Kind;
use crate::keyed_map::KeyedMap;
use crate::spec::VolumeSpec;
use crate::substances::SubstanceRegistry;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Words {
    parts: KeyedMap<Part>,
}

/// One thing a player can point at.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    name: String,
    /// Its nodes in the tank's model: left and right are two pieces of one part.
    pieces: Vec<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Materials {
    /// What a player reads a plate is made of, by its row in `materials.ron`.
    steels: KeyedMap<String>,
}

static MATERIALS: LazyLock<Materials> = LazyLock::new(|| {
    let text = include_str!("../../assets/materials/words.ron");
    Materials::parse(text, SubstanceRegistry::shipped_static())
        .unwrap_or_else(|fault| panic!("assets/materials/words.ron: {fault}"))
});

impl Materials {
    /// Refuses a word the font cannot draw, and one for no hard row of `substances`.
    fn parse(text: &str, substances: &SubstanceRegistry) -> Result<Self, String> {
        let materials: Self = ron::de::from_str(text).map_err(|err| err.to_string())?;
        for (name, word) in &materials.steels.0 {
            legible(word)?;
            (substances.hard(name)).map_err(|fault| format!("steels[{name:?}]: {fault}"))?;
        }
        Ok(materials)
    }
}

/// What a player reads a plate of the substance `name` is made of; `None` where the file has no word.
pub(crate) fn steel(name: &str) -> Option<&'static str> {
    MATERIALS.steels.0.get(name).map(String::as_str)
}

/// Refuses a word that shows nothing, and one the game's font cannot draw.
fn legible(word: &str) -> Result<(), String> {
    if word.trim().is_empty() {
        Err("the word is empty".to_owned())
    } else if crate::ui_font::drawable(word).as_deref() == Some(word) {
        Ok(())
    } else {
        Err(format!("{word:?} has letters the game's font lacks"))
    }
}

impl Words {
    /// Refuses a name the font cannot draw, and a part or a piece without a node.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let words: Self = ron::de::from_str(text).map_err(|err| err.to_string())?;
        for (id, part) in &words.parts.0 {
            legible(&part.name).map_err(|fault| format!("parts[{id:?}]: {fault}"))?;
            if part.pieces.is_empty() || part.pieces.iter().any(Vec::is_empty) {
                return Err(format!("parts[{id:?}]: name the nodes of each piece"));
            }
        }
        Ok(words)
    }

    /// Every piece, with the name of its part.
    fn pieces(&self) -> impl Iterator<Item = (&str, &[String])> {
        (self.parts.0.values()).flat_map(|part| {
            let pieces = part.pieces.iter();
            pieces.map(|piece| (part.name.as_str(), piece.as_slice()))
        })
    }

    /// What the main plate `node` is called, and the nodes of its piece, itself among them.
    pub(crate) fn piece(&self, node: &str) -> (&str, &[String]) {
        (self.pieces())
            .find(|(_, piece)| piece.iter().any(|of| of == node))
            .expect("`fit` refuses a tank with a main plate in no piece")
    }

    /// Refuses a main plate of `years`, all of one tank, that is in no piece or is of a steel without a
    /// word, and a node that is in two or is no such plate.
    pub(super) fn fit(&self, years: &[Kind]) -> Result<(), String> {
        let mut named = BTreeSet::new();
        for node in self.pieces().flat_map(|(_, piece)| piece) {
            if !named.insert(node.as_str()) {
                return Err(format!("parts: {node:?} is in two pieces"));
            }
        }
        let mut plates = BTreeSet::new();
        for kind in years {
            let geometry = kind.body().geometry();
            let main = (kind.sheet().volumes.iter())
                .filter(|(_, volume)| matches!(volume, VolumeSpec::MainArmour));
            for (node, _) in main {
                if !plates.insert(node.as_str()) {
                    continue;
                }
                if !named.contains(node.as_str()) {
                    return Err(format!("parts: the main plate {node:?} is in no piece"));
                }
                let worn = &geometry.nodes[geometry.by_name[node]].primitives;
                for substance in worn.iter().filter_map(|part| part.substance.as_ref()) {
                    if steel(&substance.name).is_none() {
                        return Err(format!(
                            "the main plate {node:?} is of {}, which has no word in \
                             assets/materials/words.ron",
                            substance.name
                        ));
                    }
                }
            }
        }
        match named.difference(&plates).next() {
            Some(node) => Err(format!("parts: no year has a main plate {node:?}")),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plate a player can point at has one name, in letters the font has, and no name outlives its
    /// plate. Without it the armour view stops the game as the mouse reaches the plate, or a renamed
    /// node keeps a name nobody sees. Mutants: `fit` that skips a side of the comparison or a node
    /// listed twice.
    #[test]
    fn every_main_plate_has_a_name_and_every_name_a_plate() {
        let kind = crate::kind::fixture();
        let years: Vec<Kind> = (super::super::shipped().0.iter())
            .filter(|other| other.id().tank == kind.id().tank)
            .map(Kind::share)
            .collect();
        let named = |nodes: &[&str]| {
            let parts: String = (nodes.iter().enumerate())
                .map(|(nth, node)| format!("\"{nth}\": (name: \"Plate\", pieces: [[{node:?}]]),"))
                .collect();
            Words::parse(&format!("(parts: {{{parts}}})")).unwrap()
        };
        let every: Vec<&str> = (kind.words().pieces())
            .flat_map(|(_, piece)| piece.iter().map(String::as_str))
            .collect();
        named(&every).fit(&years).unwrap();

        let (first, rest) = every.split_first().expect("the fixture has main plates");
        for (nodes, faulty) in [
            (rest.to_vec(), *first),
            ([&every[..], &["No_Such_Plate"]].concat(), "No_Such_Plate"),
            ([&every[..], &[*first]].concat(), *first),
        ] {
            let refused = named(&nodes).fit(&years).unwrap_err();
            assert!(refused.contains(faulty), "{refused}");
        }
        for (name, pieces) in [
            ("\u{888}", "[[\"Node\"]]"),
            (" ", "[[\"Node\"]]"),
            ("Plate", "[]"),
            ("Plate", "[[]]"),
        ] {
            let text = format!("(parts: {{\"Plate\": (name: {name:?}, pieces: {pieces})}})");
            assert!(Words::parse(&text).is_err(), "{text}");
        }
    }

    /// A steel's word stands for a row of `materials.ron`: a row renamed there leaves no word behind that
    /// nobody reads, and an empty word would show a blank label. Mutant: `Materials::parse` without the look
    /// into the registry, or into the word.
    #[test]
    fn a_word_for_no_steel_and_an_empty_one_are_refused() {
        let substances = SubstanceRegistry::shipped_static();
        let word = |name: &str| format!("(steels: {{{name:?}: \"steel\"}})");
        let worn = MATERIALS
            .steels
            .0
            .keys()
            .next()
            .expect("the shipped steels have words");
        assert!(Materials::parse(&word(worn), substances).is_ok());
        assert!(Materials::parse(&word("No_Such_Steel"), substances).is_err());
        let blank = word(worn).replace("\"steel\"", "\"\"");
        assert!(Materials::parse(&blank, substances).is_err(), "{blank}");
    }
}
