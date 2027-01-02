//! The films of clouds: fluid simulations baked into small 3D pictures by `scripts/vfx/cloud/make.py`,
//! and the stamp beside each that says how it lies there. A film's files are one set: a picture its stamp
//! was not written with stops the game at start (ADR-0011).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageLoaderSettings;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::extract_resource::ExtractResource;
use serde::Deserialize;

use crate::assets::PresentationLoads;
use crate::geometry_lod::certificate::sha256_file;

/// Under the asset root.
const FOLDER: &str = "vfx/clouds";
const MAKE: &str = "scripts/vfx/cloud/make.py";
/// The lumps every film is drawn with.
const HEAPS: &str = "heaps.ktx2";

/// What a film shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pour {
    /// A burst on level ground. The film's second axis leads away from it.
    Earth,
    /// A burst on a wall. The film's second axis leads away from it, its third up.
    Wall,
    /// The gas of a shot out of a muzzle brake: ahead and to both sides. The film's second axis leads up, its
    /// third back along the barrel.
    Brake,
    /// The same out of an open barrel, all of it ahead.
    Plain,
    /// The dust that gas lifts off the ground, a low ring. The second axis leads away from the ground.
    Ring,
}

/// What there is one of for each film is built in this order and indexed by the discriminant.
const _: () = {
    let mut place = 0;
    while place < Pour::ALL.len() {
        assert!(Pour::ALL[place] as usize == place);
        place += 1;
    }
};

impl Pour {
    pub(super) const ALL: [Self; 5] = [
        Self::Earth,
        Self::Wall,
        Self::Brake,
        Self::Plain,
        Self::Ring,
    ];

    /// Its script's name beside [`MAKE`], and what its files' names begin with.
    fn name(self) -> &'static str {
        match self {
            Self::Earth => "earth",
            Self::Wall => "wall",
            Self::Brake => "brake",
            Self::Plain => "plain",
            Self::Ring => "ring",
        }
    }

    /// Its own pictures. Dust does not glow.
    fn pictures(self) -> &'static [&'static str] {
        match self {
            Self::Earth | Self::Wall | Self::Brake | Self::Plain => {
                &["filled", "glow", "high", "low", "thickness"]
            }
            Self::Ring => &["filled", "high", "low", "thickness"],
        }
    }

    /// Resolution: how fast the lumps finer than the film go where the cloud's surface runs away from the
    /// eye, which draws them out into lines. A cloud that is smooth and pale shows them soonest; the
    /// earth's is rough and would only lose its grain.
    pub(super) fn fine_damped(self) -> f32 {
        match self {
            Self::Earth => 0.06,
            Self::Wall | Self::Brake | Self::Plain | Self::Ring => 0.4,
        }
    }

    fn stamp(self) -> &'static str {
        match self {
            Self::Earth => include_str!("../../../assets/vfx/clouds/earth.ron"),
            Self::Wall => include_str!("../../../assets/vfx/clouds/wall.ron"),
            Self::Brake => include_str!("../../../assets/vfx/clouds/brake.ron"),
            Self::Plain => include_str!("../../../assets/vfx/clouds/plain.ron"),
            Self::Ring => include_str!("../../../assets/vfx/clouds/ring.ron"),
        }
    }

    /// What its stamp says. Read once, at start, where a faulty one stops the game.
    pub(super) fn film(self) -> &'static Film {
        static FILMS: LazyLock<[Film; Pour::ALL.len()]> =
            LazyLock::new(|| Pour::ALL.map(Film::shipped));
        &FILMS[self as usize]
    }

    /// One of its [`Self::pictures`], in [`FOLDER`].
    fn file(self, picture: &str) -> String {
        format!("{}.{picture}.ktx2", self.name())
    }

    /// The files it is read from, in [`FOLDER`], in the order of their names.
    fn files(self) -> Vec<String> {
        let mut files: Vec<_> = (self.pictures().iter())
            .map(|picture| self.file(picture))
            .chain([HEAPS.into()])
            .collect();
        files.sort();
        files
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Film {
    /// The sha256 of all that makes the film, by its name beside [`MAKE`].
    #[cfg_attr(not(test), expect(dead_code, reason = "a player has no such files"))]
    made_from: BTreeMap<String, String>,
    /// The sha256 of each of [`Pour::files`].
    shipped: BTreeMap<String, String>,
    pub(super) voxels: (u32, u32, u32),
    /// Frames in a row, and rows.
    pub(super) across: u32,
    pub(super) down: u32,
    /// Voxels a side of a block that is stepped over whole when it is empty.
    pub(super) block: u32,
    /// Frames that glow, and the rows of them in the picture of the glow: none in a film without one.
    pub(super) burning: u32,
    pub(super) burning_down: u32,
    /// The box at its largest, and the place in it, 0..1, that stays still.
    pub(super) size_m: Vec3,
    pub(super) foot: Vec3,
    /// Per metre at the largest size, at a voxel's full value: of smoke and soil, and of fire.
    pub(super) thickest: f32,
    pub(super) brightest: f32,
    pub(super) frames: Vec<Frame>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Frame {
    pub(super) at_s: f32,
    /// Its box as a share of the largest.
    pub(super) grown: f32,
    /// Per metre of this frame's own box: half of its smoke is thicker.
    pub(super) dense: f32,
    /// The part of its box, 0..1, that holds anything.
    pub(super) holds: (Vec3, Vec3),
}

impl Film {
    fn shipped(pour: Pour) -> Self {
        Self::parse(pour).unwrap_or_else(|error| {
            let name = pour.name();
            panic!("{FOLDER}/{name}.ron: {error}; make the film anew with {MAKE} {name}")
        })
    }

    fn parse(pour: Pour) -> Result<Self, String> {
        let film: Self = ron::de::from_str(pour.stamp()).map_err(|error| error.to_string())?;
        let files = pour.files();
        if !film.shipped.keys().eq(&files) {
            return Err(format!(
                "shipped: the game reads {files:?}, no fewer and no others"
            ));
        }
        if (film.burning > 0) != pour.pictures().contains(&"glow") {
            return Err(format!(
                "burning: {} frames, without a glow or in spite of it",
                film.burning
            ));
        }
        let frames = &film.frames;
        if frames.len() < 2 || frames.len() != (film.across * film.down) as usize {
            return Err(format!("frames: {} do not fill its rows", frames.len()));
        }
        if film.burning as usize >= frames.len() {
            return Err("burning: no frame is left in which the fire is out".into());
        }
        if !frames.windows(2).all(|two| two[0].at_s < two[1].at_s) {
            return Err("frames: not in the order of time".into());
        }
        let mut values = (frames.iter().map(|frame| frame.grown))
            .chain(film.size_m.to_array())
            .chain([film.thickest, film.brightest]);
        if !values.all(|value| value.is_finite() && value > 0.0) {
            return Err("a size or a full value is not a positive number".into());
        }
        let filled = |frame: &Frame| frame.holds.0.cmplt(frame.holds.1).all();
        if !frames.iter().all(filled) {
            return Err("frames: one `holds` nothing".into());
        }
        // The first may hold nothing but fire.
        if !(frames.iter()).all(|frame| frame.dense.is_finite() && frame.dense >= 0.0) {
            return Err("frames: a `dense` is not a number from 0 up".into());
        }
        Ok(film)
    }

    /// The frame shown `age` seconds in, and how far on the way to the next, 0..1. A frame's picture
    /// holds the next one's thickness too, so the last frame is never shown by itself.
    pub(super) fn at(&self, age: f32) -> (usize, f32) {
        let next = self.frames.partition_point(|frame| frame.at_s <= age);
        let frame = next.saturating_sub(1).min(self.frames.len() - 2);
        let (from, to) = (self.frames[frame].at_s, self.frames[frame + 1].at_s);
        (frame, ((age - from) / (to - from)).clamp(0.0, 1.0))
    }

    /// When the last of its fire is out, s.
    pub(super) fn fire_ends_s(&self) -> f32 {
        self.frames[self.burning as usize].at_s
    }

    /// The part of `frame`'s box that holds anything, m from the place that stays still.
    pub(super) fn holds_m(&self, frame: &Frame) -> (Vec3, Vec3) {
        let there = |share: Vec3| (share - self.foot) * self.size_m * frame.grown;
        (there(frame.holds.0), there(frame.holds.1))
    }

    /// How much room the cloud takes at size 1 when it has grown, m³: an egg in the part of its last box that
    /// holds anything.
    pub(super) fn cloud_m3(&self) -> f32 {
        let last = self.frames.last().expect("a film has frames");
        let (low, high) = self.holds_m(last);
        std::f32::consts::PI / 6.0 * (high - low).element_product()
    }

    /// Refuse a picture under `assets` that the stamp was not written with.
    pub(super) fn verify(&self, assets: &Path) {
        for (name, written) in &self.shipped {
            let file = assets.join(FOLDER).join(name);
            let found = sha256_file(&file)
                .unwrap_or_else(|error| panic!("{}: cannot be read: {error}", file.display()));
            assert!(
                found == *written,
                "{}: not the file its film's stamp was written with; hydrate it with git lfs pull, or \
                 make the film anew with {MAKE}",
                file.display()
            );
        }
    }
}

/// The films' pictures, on their way to the graphics card.
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub(super) struct Pictures {
    /// Beside [`Pour::ALL`].
    pub(super) films: [FilmPictures; Pour::ALL.len()],
    pub(super) heaps: Handle<Image>,
}

#[derive(Clone)]
pub(super) struct FilmPictures {
    pub(super) thickness: Handle<Image>,
    /// None in a film that does not glow.
    pub(super) glow: Option<Handle<Image>>,
    pub(super) light_high: Handle<Image>,
    pub(super) light_low: Handle<Image>,
    pub(super) filled: Handle<Image>,
}

impl Pictures {
    /// Ask for them, and make the warm-up wait.
    pub(super) fn load(assets: &AssetServer, required: &mut PresentationLoads) -> Self {
        let mut ask = |name: String| {
            let path = format!("{FOLDER}/{name}");
            let picture: Handle<Image> = assets
                .load_builder()
                .with_settings(|settings: &mut ImageLoaderSettings| {
                    settings.is_srgb = false;
                    settings.asset_usage = RenderAssetUsages::RENDER_WORLD;
                })
                .load(path.clone());
            required.0.push((path, picture.clone().untyped()));
            picture
        };
        let films = Pour::ALL.map(|pour| {
            let glows = pour.pictures().contains(&"glow");
            let mut picture = |name| ask(pour.file(name));
            FilmPictures {
                thickness: picture("thickness"),
                glow: glows.then(|| picture("glow")),
                light_high: picture("high"),
                light_low: picture("low"),
                filled: picture("filled"),
            }
        });
        Self {
            films,
            heaps: ask(HEAPS.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The film shown is the one its stamp names, made by the scripts as they stand: a picture or a script
    /// changed alone is found here, before a player's game stops over it.
    #[test]
    fn a_film_is_the_one_its_stamp_was_written_with() {
        let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join(MAKE);
        for pour in Pour::ALL {
            let film = pour.film();
            film.verify(&crate::assets::asset_root());
            for (name, written) in &film.made_from {
                let found = sha256_file(&scripts.with_file_name(name)).unwrap();
                assert_eq!(found, *written, "{name}: run {MAKE} {}", pour.name());
            }
        }
    }

    /// A cloud's looks run on through its whole film without a jump: each moment lies between the two
    /// frames whose thickness one picture holds, and past the end it rests on the last pair.
    #[test]
    fn every_moment_lies_between_two_frames() {
        for film in Pour::ALL.map(Pour::film) {
            let last = film.frames.len() - 1;
            for (i, two) in film.frames.windows(2).enumerate() {
                assert_eq!(film.at(two[0].at_s), (i, 0.0));
                let (frame, on) = film.at(0.5 * (two[0].at_s + two[1].at_s));
                assert_eq!(frame, i);
                assert!((on - 0.5).abs() < 1e-3);
            }
            assert_eq!(film.at(film.frames[last].at_s * 2.0), (last - 1, 1.0));
        }
    }
}
