//! The period photographs a player sees beside what is told of a tank: `assets/photographs/`, whose `cc.txt` says
//! where each is from and on which terms it is shown.

use std::sync::LazyLock;

use bevy::prelude::*;
use serde::Deserialize;

use crate::assets::{asset_root, require_file};
use crate::keyed_map::KeyedMap;
use crate::kind::words::legible;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Photograph {
    /// The words under it: what it shows, and who made it on which terms.
    pub(crate) shows: String,
    pub(crate) credit: String,
}

static SHIPPED: LazyLock<KeyedMap<Photograph>> = LazyLock::new(|| {
    const FILE: &str = "assets/photographs/photographs.ron";
    parse(include_str!("../assets/photographs/photographs.ron"))
        .unwrap_or_else(|fault| panic!("{FILE}: {fault}"))
});

/// Refuses words the font cannot draw, and none: every author is named.
fn parse(text: &str) -> Result<KeyedMap<Photograph>, String> {
    let all: KeyedMap<Photograph> = ron::de::from_str(text).map_err(|err| err.to_string())?;
    for (name, photograph) in &all.0 {
        for words in [&photograph.shows, &photograph.credit] {
            legible(words).map_err(|fault| format!("{name:?}: {fault}"))?;
        }
    }
    Ok(all)
}

/// The one called `name`; `None` where there is none.
pub(crate) fn find(name: &str) -> Option<&'static Photograph> {
    SHIPPED.0.get(name)
}

/// The picture itself, under the asset root.
pub(crate) fn file(name: &str) -> String {
    format!("photographs/{name}.jpg")
}

/// A picture that is missing stops the start, not the player at the button.
pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Startup, || {
        for name in SHIPPED.0.keys() {
            require_file(&asset_root(), &file(name), "photographs");
        }
    });
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use bevy::asset::RenderAssetUsages;
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};

    use super::*;
    use crate::battle_mode::Lineup;
    use crate::overlay::look;

    /// Each picture is told of by a tank and has its words and its terms, and its file is one that can be drawn
    /// in the shape of its frame: one without its line in `cc.txt` ships against its licence, and one that does not
    /// decode is an empty frame over a credit.
    #[test]
    fn each_photograph_can_be_drawn_and_has_its_terms() {
        let folder = asset_root().join("photographs");
        let named: BTreeSet<String> = SHIPPED.0.keys().cloned().collect();
        let files: BTreeSet<String> = std::fs::read_dir(&folder)
            .expect("the folder")
            .map(|entry| entry.expect("an entry").file_name())
            .filter_map(|file| Some(file.to_str()?.strip_suffix(".jpg")?.to_owned()))
            .collect();
        assert_eq!(files, named);

        let mut shown = BTreeSet::new();
        let lineup = Lineup::of_every_shipped_kind();
        for kind in lineup.tanks().flatten() {
            shown.extend(kind.variant().facts.photographs.iter().cloned());
            for paint in kind.livery().paints() {
                shown.extend(
                    kind.history()
                        .paint(&paint.name)
                        .photographs
                        .iter()
                        .cloned(),
                );
            }
        }
        assert_eq!(shown, named);

        let terms = std::fs::read_to_string(folder.join("cc.txt")).expect("the terms");
        let shape = look::get().lobby.photograph_shape.0;
        for name in &named {
            assert!(terms.contains(&format!("\n  {name}.jpg: ")), "{name}");
            let bytes = std::fs::read(asset_root().join(file(name))).expect("just listed");
            let size = Image::from_buffer(
                &bytes,
                ImageType::Extension("jpg"),
                CompressedImageFormats::NONE,
                true,
                ImageSampler::Default,
                RenderAssetUsages::MAIN_WORLD,
            )
            .unwrap_or_else(|fault| panic!("{name}: {fault}"))
            .size()
            .as_vec2();
            assert_eq!(size.x, shape * size.y, "{name}");
        }
    }
}
