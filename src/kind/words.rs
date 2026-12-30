//! What a player reads of a tank's parts (`assets/<tank>/<tank>.words.ron`, one text for all its years) and
//! of what they are made of (`assets/materials/words.ron`). The client shows them; the server reads them as the first gate
//! that can refuse a fault. Neither is in a digest of `net::compatibility`: no word is part of the game's
//! rules.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use serde::Deserialize;

use super::Kind;
use crate::guns::GunRegistry;
use crate::keyed_map::KeyedMap;
use crate::spec::{Feed, TankSpec};
use crate::substances::SubstanceRegistry;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Words {
    parts: KeyedMap<Part>,
    /// Each by the name the parts it is of give it.
    cards: KeyedMap<Card>,
}

/// One thing a player can point at. Its texts may hold figures of the sheet, which [`filled`] writes in.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Part {
    pub(crate) name: String,
    /// What it is for, where its card does not say it.
    pub(crate) line: Option<String>,
    pub(crate) sure: Sure,
    /// Where its shape and place are from.
    pub(crate) how: String,
    /// It is there while one of these is.
    pub(crate) layers: Vec<Layer>,
    /// Its nodes in the tank's model and in its inside: left and right are two pieces of one part.
    pieces: Vec<Vec<String>>,
    /// Where it, or a word of it, is of some years only.
    years: Option<BTreeSet<u16>>,
    /// Of [`Words::cards`].
    card: Option<String>,
}

/// What can be there or not of a tank a player looks at.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum Layer {
    Fittings,
    Armour,
    Gear,
    Gun,
    Crew,
    Shells,
    Drive,
    Cooling,
}

/// How well a part's shape and place are known.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(try_from = "u8")]
pub(crate) enum Sure {
    Drawn,
    Partly,
    Guessed,
}

impl TryFrom<u8> for Sure {
    type Error = &'static str;

    fn try_from(sure: u8) -> Result<Self, Self::Error> {
        match sure {
            1 => Ok(Self::Drawn),
            2 => Ok(Self::Partly),
            3 => Ok(Self::Guessed),
            _ => Err("sure is 1 from drawings, 2 partly reconstructed or 3 reconstructed"),
        }
    }
}

/// What there is to read of the make of a part.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Card {
    pub(crate) name: String,
    pub(crate) what: Option<String>,
    pub(crate) rows: Vec<(String, String)>,
    pub(crate) more: Vec<String>,
    /// The titles of what it was read in.
    pub(crate) sources: Vec<String>,
}

impl Part {
    /// Whether it is in one of `layers`.
    pub(crate) fn is_in(&self, layers: &[Layer]) -> bool {
        self.layers.iter().any(|layer| layers.contains(layer))
    }

    fn is_of(&self, year: u16) -> bool {
        self.years
            .as_ref()
            .is_none_or(|years| years.contains(&year))
    }

    fn texts(&self) -> impl Iterator<Item = &str> {
        ([&self.name, &self.how].into_iter().chain(&self.line)).map(String::as_str)
    }
}

impl Card {
    fn texts(&self) -> impl Iterator<Item = &str> {
        let rows = self.rows.iter().flat_map(|(what, says)| [what, says]);
        (std::iter::once(&self.name).chain(&self.what))
            .chain(rows)
            .chain(self.more.iter().chain(&self.sources))
            .map(String::as_str)
    }
}

/// Where a node of a tank's models belongs: its part, by the id there, and which of its pieces.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Spot {
    pub(crate) part: String,
    pub(crate) piece: usize,
}

/// `text` with every `{figure}` in it as `sheet` has it.
pub(crate) fn filled(text: &str, sheet: &TankSpec) -> Result<String, String> {
    let (mut said, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once('{') {
        let (name, after) =
            (after.split_once('}')).ok_or_else(|| format!("{text:?}: an open {{"))?;
        said += before;
        said += &figure(name, sheet)
            .ok_or_else(|| format!("{text:?}: the sheet has no figure {name:?}"))?;
        rest = after;
    }
    Ok(said + rest)
}

/// A figure of the sheet by the name a card gives it, in the unit the card's words state.
fn figure(name: &str, sheet: &TankSpec) -> Option<String> {
    let gun = sheet.main_gun();
    let whole = |figure: f32| format!("{figure:.0}");
    // How far the gun turns off level, degrees.
    let turns = |end: fn(f32, f32) -> f32| {
        let servo = &sheet.servos[&sheet.gunner.as_ref()?.pitch];
        let (low, high) = servo.travel_limits()?;
        Some(whole(end(low, high).to_degrees()))
    };
    match name {
        "mass" => {
            let tonnes = format!("{:.1}", sheet.mass / 1000.0);
            Some(tonnes.trim_end_matches(".0").to_owned())
        }
        "shells" => match &gun.feed {
            Feed::Shells { racks, .. } => {
                let places = racks.groups().iter().map(|group| u32::from(group.places));
                Some(places.sum::<u32>().to_string())
            }
            Feed::Belts { .. } => None,
        },
        "belt" => Some(sheet.belts.as_ref()?.unit.0.to_string()),
        "gun_up" => turns(|_, high| high),
        "gun_down" => turns(|low, _| -low),
        // Centimetres to the stop.
        "recoil" => Some(whole(gun.recoil?.max_length * 100.0)),
        _ => {
            let round = name.strip_prefix("muzzle_speed ")?;
            let fired = GunRegistry::shipped().round(&gun.gun, round).ok()?;
            Some(whole(fired.muzzle_speed))
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Materials {
    /// What a player reads a piece is made of, by its row in `materials.ron`.
    matters: KeyedMap<String>,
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
        for (name, word) in &materials.matters.0 {
            legible(word)?;
            (substances.hard(name)).map_err(|fault| format!("matters[{name:?}]: {fault}"))?;
        }
        Ok(materials)
    }
}

/// What a player reads a piece of the substance `name` is made of; `None` where the file has no word.
pub(crate) fn matter(name: &str) -> Option<&'static str> {
    MATERIALS.matters.0.get(name).map(String::as_str)
}

/// Refuses a word that shows nothing, and one the game's font cannot draw.
pub(crate) fn legible(word: &str) -> Result<(), String> {
    if word.trim().is_empty() {
        Err("the word is empty".to_owned())
    } else if crate::ui_font::drawable(word).as_deref() == Some(word) {
        Ok(())
    } else {
        Err(format!("{word:?} has letters the game's font lacks"))
    }
}

impl Words {
    /// Refuses a text the font cannot draw, a part without a layer, a part or a piece without a node, and a card
    /// that is not there or is of no part.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let words: Self = ron::de::from_str(text).map_err(|err| err.to_string())?;
        for (id, part) in &words.parts.0 {
            (part.texts().try_for_each(legible))
                .map_err(|fault| format!("parts[{id:?}]: {fault}"))?;
            if part.pieces.is_empty() || part.pieces.iter().any(Vec::is_empty) {
                return Err(format!("parts[{id:?}]: name the nodes of each piece"));
            }
            if part.layers.is_empty() {
                return Err(format!("parts[{id:?}]: name the layers it is in"));
            }
            if part.line.is_none() && part.card.is_none() {
                return Err(format!(
                    "parts[{id:?}]: say what it is, in a line or a card"
                ));
            }
            if let Some(card) = part
                .card
                .as_ref()
                .filter(|&card| !words.cards.0.contains_key(card))
            {
                return Err(format!("parts[{id:?}]: there is no card {card:?}"));
            }
        }
        for (id, card) in &words.cards.0 {
            (card.texts().try_for_each(legible))
                .map_err(|fault| format!("cards[{id:?}]: {fault}"))?;
            if !words
                .parts
                .0
                .values()
                .any(|part| part.card.as_ref() == Some(id))
            {
                return Err(format!("cards[{id:?}]: no part has it"));
            }
        }
        Ok(words)
    }

    /// The part with the id of a [`Spot`] here.
    pub(crate) fn part(&self, id: &str) -> &Part {
        (self.parts.0.get(id)).expect("a spot names a part of the words it was found in")
    }

    /// The card of `part`, one of these.
    pub(crate) fn card(&self, part: &Part) -> Option<&Card> {
        let card = part.card.as_ref()?;
        Some(
            self.cards
                .0
                .get(card)
                .expect("`parse` refuses a part whose card is not there"),
        )
    }

    /// Every piece of a tank of `year`: where it is, and its nodes.
    pub(crate) fn pieces(&self, year: u16) -> impl Iterator<Item = (Spot, &[String])> {
        let parts = self
            .parts
            .0
            .iter()
            .filter(move |(_, part)| part.is_of(year));
        parts.flat_map(|(id, part)| {
            let spot = move |piece| Spot {
                part: id.clone(),
                piece,
            };
            (part.pieces.iter().enumerate()).map(move |(nth, piece)| (spot(nth), piece.as_slice()))
        })
    }

    /// Where `node` belongs, and the nodes of its piece, itself among them. `None` for a component no one sees from
    /// outside ([`Self::fit`]).
    pub(crate) fn piece(&self, year: u16, node: &str) -> Option<(Spot, &[String])> {
        (self.pieces(year)).find(|(_, piece)| piece.iter().any(|of| of == node))
    }

    /// Where the armour or component `node` of the sheet belongs: with its piece, or in the part a component no one
    /// sees from outside shares its name with.
    pub(crate) fn volume(&self, year: u16, node: &str) -> Option<Spot> {
        if let Some((spot, _)) = self.piece(year, node) {
            return Some(spot);
        }
        let part = self.parts.0.get(node)?;
        part.is_of(year).then(|| Spot {
            part: node.to_owned(),
            piece: 0,
        })
    }

    /// Refuses, in one of `years`, all of one tank: a node in two pieces, armour that is in none, a component
    /// without a name, a volume in a piece or a track that is of a matter without a word, a track whose first shoe
    /// is in no piece, and a figure the sheet lacks. What else is no volume is held against the models a client
    /// draws (`crate::tank_viewer`).
    pub(super) fn fit(&self, years: &[Kind]) -> Result<(), String> {
        let worded = |what: &str, substance: &str| match matter(substance) {
            Some(_) => Ok(()),
            None => Err(format!(
                "the {what} is of {substance}, which has no word in assets/materials/words.ron"
            )),
        };
        for kind in years {
            let (year, sheet) = (kind.id().year, kind.sheet());
            let mut named = BTreeSet::new();
            for (spot, piece) in self.pieces(year) {
                let part = self.part(&spot.part);
                for text in part
                    .texts()
                    .chain(self.card(part).into_iter().flat_map(Card::texts))
                {
                    filled(text, sheet)?;
                }
                for node in piece {
                    if !named.insert(node.as_str()) {
                        return Err(format!("parts: {node:?} is in two pieces in {year}"));
                    }
                }
            }
            let geometry = kind.body().geometry();
            for node in sheet.volumes.keys() {
                if !named.contains(node.as_str()) {
                    let (whole, volume) = sheet.volume_on(node).expect("a volume of the sheet");
                    let is_armour = volume.component().is_none();
                    if is_armour || self.volume(year, whole).is_none() {
                        return Err(format!(
                            "parts: {node:?} is in no piece in {year}, and is no component with a part of its name"
                        ));
                    }
                    continue;
                }
                let worn = &geometry.nodes[geometry.by_name[node]].primitives;
                for substance in worn.iter().filter_map(|part| part.substance.as_ref()) {
                    worded(&format!("volume {node:?}"), &substance.name)?;
                }
            }
            let shoe = &sheet.track.shoes[0].node;
            if !named.contains(shoe.as_str()) {
                return Err(format!(
                    "parts: {shoe:?}, the track's first shoe, is in no piece in {year}"
                ));
            }
            worded("track", &sheet.track.substance)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::VolumeSpec;

    /// A part of `nodes`, one piece each, with `more` of its fields.
    fn part(more: &str, nodes: &[&str]) -> Result<Words, String> {
        written(more, nodes, &[], "")
    }

    /// The same beside a part with each of these `names`, and beside `cards`.
    fn written(more: &str, nodes: &[&str], names: &[&str], cards: &str) -> Result<Words, String> {
        let part = |id: &str, nodes: &[&str]| {
            let pieces: Vec<[&str; 1]> = nodes.iter().map(|&node| [node]).collect();
            format!(
                r#"{id:?}: (name: "Part", sure: 1, how: "Seen", layers: [Armour], pieces: {pieces:?}, {more}),"#
            )
        };
        let named = names
            .iter()
            .map(|name| part(name, &[format!("{name}'s drawing").as_str()]));
        let parts = part("Part", nodes) + &named.collect::<String>();
        Words::parse(&format!(
            "#![enable(implicit_some)](parts: {{{parts}}}, cards: {{{cards}}})"
        ))
    }

    /// A plate a player can point at is in one piece, a component has a name, and what a card says of a tank is
    /// what its sheet says. Without it the armour view stops the game as the mouse reaches the plate, the damage
    /// model view as the tank lands, a left and a right side both answer for one node, or a card shows a figure's
    /// name instead of the figure. Mutants: `fit` that takes a tank with a plate left out, a component no part is
    /// named after, a node listed twice or a figure nobody has.
    #[test]
    fn words_fit_their_tank() {
        let kind = crate::kind::fixture();
        let years: Vec<Kind> = (super::super::shipped().0.iter())
            .filter(|other| other.id().tank == kind.id().tank)
            .map(Kind::share)
            .collect();
        let pieces: Vec<_> = kind.words().pieces(kind.id().year).collect();
        let every: Vec<&str> = (pieces.iter())
            .flat_map(|(_, piece)| piece.iter().map(String::as_str))
            .collect();
        let line = r#"line: "It weighs {mass} t""#;
        let inside: Vec<&str> = (kind.sheet().volumes.iter())
            .filter(|(_, volume)| volume.component().is_some())
            .map(|(node, _)| node.as_str())
            .filter(|node| !every.contains(node))
            .collect();
        let fit = |line, nodes: &[&str], names: &[&str]| {
            (written(line, nodes, names, "").unwrap()).fit(&years)
        };
        fit(line, &every, &inside).unwrap();
        let (&nameless, named) = inside.split_first().expect("the fixture has a crew");
        let refused = fit(line, &every, named).unwrap_err();
        assert!(refused.contains(nameless), "{refused}");

        let (plate, _) = (kind.sheet().volumes.iter())
            .find(|(_, volume)| matches!(volume, VolumeSpec::MainArmour))
            .expect("the fixture has main plates");
        let plate = plate.as_str();
        let without: Vec<&str> = (every.iter().copied())
            .filter(|&node| node != plate)
            .collect();
        let twice = [&every[..], &[plate]].concat();
        for (line, nodes, faulty) in [
            (line, without, plate),
            (line, twice, plate),
            (r#"line: "{no_such}""#, every, "no_such"),
        ] {
            let refused = fit(line, &nodes, &inside).unwrap_err();
            assert!(refused.contains(faulty), "{refused}");
        }
    }

    /// A player reads each part's texts in full: one that is empty or that the font cannot draw, or a part
    /// with nothing to say, is refused with the file; so is a part whose card is not there, which would stop the
    /// game at the click. Mutants: a card's row left out of `Card::texts`, a part that needs neither line nor
    /// card, a card's name taken unseen.
    #[test]
    fn a_part_nobody_can_read_is_refused() {
        let with = |says: &str, nodes: &[&str]| {
            let card = format!(
                r#""Card": (name: "Card", rows: [("Row", "{says}")], more: [], sources: [])"#
            );
            written(r#"card: "Card""#, nodes, &[], &card)
        };
        assert!(with("figure", &["Node"]).is_ok());
        assert!(with("\u{888}", &["Node"]).is_err());
        assert!(with(" ", &["Node"]).is_err());
        assert!(part("", &["Node"]).is_err());
        assert!(with("figure", &[]).is_err());
        assert!(part(r#"card: "Card""#, &["Node"]).is_err());
    }

    /// A matter's word stands for a row of `materials.ron`: a row renamed there leaves no word behind that
    /// nobody reads, and an empty word would show a blank label. Mutant: `Materials::parse` without the look
    /// into the registry, or into the word.
    #[test]
    fn a_word_for_no_matter_and_an_empty_one_are_refused() {
        let substances = SubstanceRegistry::shipped_static();
        let word = |name: &str| format!("(matters: {{{name:?}: \"steel\"}})");
        let worn = MATERIALS
            .matters
            .0
            .keys()
            .next()
            .expect("the shipped matters have words");
        assert!(Materials::parse(&word(worn), substances).is_ok());
        assert!(Materials::parse(&word("No_Such_Matter"), substances).is_err());
        let blank = word(worn).replace("\"steel\"", "\"\"");
        assert!(Materials::parse(&blank, substances).is_err(), "{blank}");
    }
}
