//! What is known of a tank's variants and paints (`assets/<tank>/<tank>.history.ron`, one text for all its
//! years): the Garage shows it. No word of it is in a digest of `net::compatibility`, as of
//! [`super::words`].

use serde::Deserialize;

use super::Kind;
use super::livery::Livery;
use super::words::legible;
use crate::keyed_map::KeyedMap;
use crate::photographs;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct History {
    /// By the year the sheet has each in.
    variants: KeyedMap<Variant>,
    /// By the name the livery gives each.
    paints: KeyedMap<Facts>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Variant {
    pub(crate) name: String,
    pub(crate) facts: Facts,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Facts {
    /// What each is about, and what it says.
    pub(crate) rows: Vec<(String, String)>,
    /// The titles of what they were read in.
    pub(crate) sources: Vec<String>,
    /// By their names in [`crate::photographs`], the one to see first ahead; there may be none.
    pub(crate) photographs: Vec<String>,
}

impl History {
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        ron::de::from_str(text).map_err(|err| err.to_string())
    }

    /// Refuses, in the file of a tank of `years` and `livery`, a variant or a paint without an entry, an
    /// entry of neither, one that says nothing or not where it was read, a text the font cannot draw, and a
    /// photograph that is not there or is named twice.
    pub(super) fn fit(&self, years: &[Kind], livery: &Livery) -> Result<(), String> {
        let years: Vec<String> = (years.iter())
            .map(|kind| kind.id().year.to_string())
            .collect();
        let paints: Vec<String> = (livery.paints().iter())
            .map(|paint| paint.name.clone())
            .collect();
        same("variants", self.variants.0.keys(), &years)?;
        same("paints", self.paints.0.keys(), &paints)?;
        let variants = self.variants.0.iter();
        let named = variants.map(|(year, variant)| (year, Some(&variant.name), &variant.facts));
        let of_paints = self
            .paints
            .0
            .iter()
            .map(|(name, facts)| (name, None, facts));
        for (key, name, facts) in named.chain(of_paints) {
            let refused = |fault: String| format!("{key:?}: {fault}");
            if facts.rows.is_empty() || facts.sources.is_empty() {
                return Err(refused("it needs a row and a source".to_owned()));
            }
            let rows = facts.rows.iter().flat_map(|(about, says)| [about, says]);
            for text in rows.chain(&facts.sources).chain(name) {
                legible(text).map_err(refused)?;
            }
            for (nth, name) in facts.photographs.iter().enumerate() {
                if photographs::find(name).is_none() {
                    return Err(refused(format!("there is no photograph {name:?}")));
                }
                if facts.photographs[..nth].contains(name) {
                    return Err(refused(format!("the photograph {name:?} is there twice")));
                }
            }
        }
        Ok(())
    }

    pub(super) fn variant(&self, year: u16) -> &Variant {
        (self.variants.0.get(&year.to_string())).expect("`fit` refuses a year without an entry")
    }

    /// Of the paint called `name`.
    pub(crate) fn paint(&self, name: &str) -> &Facts {
        (self.paints.0.get(name)).expect("`fit` refuses a paint without an entry")
    }
}

/// Refuses `entries` that are not one for each of `wanted`.
fn same<'a>(
    list: &str,
    entries: impl Iterator<Item = &'a String>,
    wanted: &[String],
) -> Result<(), String> {
    let entries: Vec<&String> = entries.collect();
    if let Some(name) = wanted.iter().find(|name| !entries.contains(name)) {
        return Err(format!("{list}: {name:?} has no entry"));
    }
    match entries.iter().find(|name| !wanted.contains(name)) {
        Some(name) => Err(format!("{list}: {name:?} is not of this tank")),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each entry is of a year or a paint the tank has, and each of those has one that says something: a name
    /// that moved in the sheet or the livery alone would leave the Garage without a word for it, in a panic
    /// as the player opens it, and so would a photograph that is not there. Fixtures: a shipped tank's file with
    /// one thing changed.
    #[test]
    fn a_file_that_does_not_fit_its_tank_or_the_photographs_is_refused() {
        let kind = crate::kind::fixture();
        let (year, paint) = (kind.id().year, &kind.livery().paints()[0].name);
        let shown = |paint: &str, year: u16, row: &str, photograph: &str| {
            let others = (kind.livery().paints().iter().skip(1))
                .map(|paint| {
                    format!(
                        "{:?}: (rows: [(\"a\", \"b\")], sources: [\"c\"], photographs: []),",
                        paint.name
                    )
                })
                .collect::<String>();
            let text = format!(
                "(variants: {{\"{year}\": (name: \"A\", facts: (rows: [(\"a\", \"b\")], sources: [\"c\"], photographs: []))}},
                  paints: {{{paint:?}: (rows: [{row}], sources: [\"c\"], photographs: [{photograph}]), {others}}})"
            );
            let years = [kind.share()];
            History::parse(&text).and_then(|history| history.fit(&years, kind.livery()))
        };
        let read = |paint: &str, year: u16, row: &str| shown(paint, year, row, "");
        let row = "(\"a\", \"b\")";
        let there = (kind.variant().facts.photographs.first()).expect("a tank with a photograph");
        let twice = format!("{there:?}, {there:?}");
        assert_eq!(read(paint, year, row), Ok(()));
        for (refused, says) in [
            (read("No such paint", year, row), paint.as_str()),
            (read(paint, year + 1, row), &year.to_string()),
            (read(paint, year, ""), "a row and a source"),
            (read(paint, year, "(\"a\", \"\u{4e1c}\")"), "font"),
            (
                shown(paint, year, row, "\"No such picture\""),
                "No such picture",
            ),
            (shown(paint, year, row, &twice), "twice"),
        ] {
            let refused = refused.expect_err(says);
            assert!(refused.contains(says), "{refused}");
        }
    }
}
