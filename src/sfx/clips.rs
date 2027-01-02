//! The game's recordings, by what they are of.
//!
//! This repository holds their register alone (`assets/sfx/clips.ron`). A person's run reads them
//! out of `assets/sound.pack`, which `scripts/sound-pack` fetches, and stops while loading when that
//! is missing or another. A run nobody sits at ([`Unattended`]) opens no sound device and needs no
//! pack: its every clip is silence.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use bevy_seedling::prelude::AudioSample;
use serde::Deserialize;
use serde::de::IgnoredAny;

use super::engine::Cuts;
use super::output::RATE;
use crate::assets::{PresentationLoads, asset_root, require_file};
use crate::geometry_lod::certificate::sha256;
use crate::provenance::from_shipped_str;
use crate::unattended::Unattended;
use crate::vfx::ViewRng;

const PACK: &str = "sound.pack";
/// The one file of the pack that is no clip: the [`Cuts`] of the engines' recordings.
pub(super) const CUTS: &str = "engines.ron";
const FETCHED: &str = "the game's recordings, which scripts/sound-pack fetches";

/// One `T` for each kind of recording; the register says what each is of.
#[derive(Resource, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recordings<T: Send + Sync + 'static> {
    pub click: T,
    pub crack: T,
    pub shot_small: T,
    pub shot_middle: T,
    pub shot_big: T,
    pub slap: T,
    pub hull: T,
    pub land: T,
    pub run_out: T,
    pub breech_open: T,
    pub case: T,
    pub room: T,
    pub passing: T,
    pub burst_shot: T,
    pub bolt_back: T,
    pub bolt_home: T,
    pub belt_on_by_one: T,
    pub drum_on_by_one: T,
    pub case_in_bag: T,
    pub case_on_cases: T,
    pub petrol_outside: T,
    pub petrol_inside: T,
    pub diesel_outside: T,
    pub diesel_inside: T,
    pub gear_whine: T,
    pub gear_howl: T,
    pub fans: T,
    pub gear_change: T,
    pub breech_shut: T,
    pub cloth: T,
    pub breath: T,
    pub nose: T,
    pub palm: T,
    pub shove: T,
    pub scrape: T,
    pub rim: T,
    pub grab: T,
    pub boot: T,
    pub unclip: T,
    pub clip: T,
    pub set_down: T,
    pub rack_full: T,
    pub fiddle: T,
    pub knock: T,
    pub belt_off: T,
    pub belt_on: T,
    pub belt_laid: T,
    pub gun_cover: T,
    pub gun_cocked: T,
    pub link: T,
    pub clunk: T,
    pub squeak: T,
    pub bump: T,
    pub clod: T,
    pub ground_dirt: T,
    pub ground_mud: T,
    pub rumble: T,
    pub traverse_knock: T,
    pub traverse_electric: T,
    pub traverse_oil: T,
    pub traverse_pump: T,
    pub traverse_teeth: T,
    pub traverse_ring: T,
    pub brick_small: T,
    pub brick_middle: T,
    pub brick_large: T,
    pub brick_wall: T,
    pub timber_crack: T,
    pub timber_creak: T,
    pub timber_small: T,
    pub timber_middle: T,
    pub timber_large: T,
    pub trunk_crack: T,
    pub trunk_tears: T,
    pub trunk_cracks_on: T,
    pub trunk: T,
    pub crown_lands: T,
    pub branch_small: T,
    pub branch_large: T,
    pub on_earth: T,
    pub weight_lands: T,
    pub hull_thud: T,
    pub hull_clank: T,
    pub masonry_dragged: T,
    pub timber_dragged: T,
    pub rubble_light: T,
    pub rubble_heavy: T,
    pub crumble: T,
    pub twigs: T,
    pub bark: T,
    pub crackle: T,
    pub crown: T,
    pub foliage: T,
    pub hull_on_masonry: T,
    pub hull_on_timber: T,
    pub shell_edge: T,
    pub shell_body: T,
    pub shell_low: T,
    pub shell_clod: T,
    pub earth_falls: T,
}

impl<T: Send + Sync + 'static> Recordings<T> {
    fn map<U: Send + Sync + 'static>(&self, mut to: impl FnMut(&T) -> U) -> Recordings<U> {
        Recordings {
            click: to(&self.click),
            crack: to(&self.crack),
            shot_small: to(&self.shot_small),
            shot_middle: to(&self.shot_middle),
            shot_big: to(&self.shot_big),
            slap: to(&self.slap),
            hull: to(&self.hull),
            land: to(&self.land),
            run_out: to(&self.run_out),
            breech_open: to(&self.breech_open),
            case: to(&self.case),
            room: to(&self.room),
            passing: to(&self.passing),
            burst_shot: to(&self.burst_shot),
            bolt_back: to(&self.bolt_back),
            bolt_home: to(&self.bolt_home),
            belt_on_by_one: to(&self.belt_on_by_one),
            drum_on_by_one: to(&self.drum_on_by_one),
            case_in_bag: to(&self.case_in_bag),
            case_on_cases: to(&self.case_on_cases),
            petrol_outside: to(&self.petrol_outside),
            petrol_inside: to(&self.petrol_inside),
            diesel_outside: to(&self.diesel_outside),
            diesel_inside: to(&self.diesel_inside),
            gear_whine: to(&self.gear_whine),
            gear_howl: to(&self.gear_howl),
            fans: to(&self.fans),
            gear_change: to(&self.gear_change),
            breech_shut: to(&self.breech_shut),
            cloth: to(&self.cloth),
            breath: to(&self.breath),
            nose: to(&self.nose),
            palm: to(&self.palm),
            shove: to(&self.shove),
            scrape: to(&self.scrape),
            rim: to(&self.rim),
            grab: to(&self.grab),
            boot: to(&self.boot),
            unclip: to(&self.unclip),
            clip: to(&self.clip),
            set_down: to(&self.set_down),
            rack_full: to(&self.rack_full),
            fiddle: to(&self.fiddle),
            knock: to(&self.knock),
            belt_off: to(&self.belt_off),
            belt_on: to(&self.belt_on),
            belt_laid: to(&self.belt_laid),
            gun_cover: to(&self.gun_cover),
            gun_cocked: to(&self.gun_cocked),
            link: to(&self.link),
            clunk: to(&self.clunk),
            squeak: to(&self.squeak),
            bump: to(&self.bump),
            clod: to(&self.clod),
            ground_dirt: to(&self.ground_dirt),
            ground_mud: to(&self.ground_mud),
            rumble: to(&self.rumble),
            traverse_knock: to(&self.traverse_knock),
            traverse_electric: to(&self.traverse_electric),
            traverse_oil: to(&self.traverse_oil),
            traverse_pump: to(&self.traverse_pump),
            traverse_teeth: to(&self.traverse_teeth),
            traverse_ring: to(&self.traverse_ring),
            brick_small: to(&self.brick_small),
            brick_middle: to(&self.brick_middle),
            brick_large: to(&self.brick_large),
            brick_wall: to(&self.brick_wall),
            timber_crack: to(&self.timber_crack),
            timber_creak: to(&self.timber_creak),
            timber_small: to(&self.timber_small),
            timber_middle: to(&self.timber_middle),
            timber_large: to(&self.timber_large),
            trunk_crack: to(&self.trunk_crack),
            trunk_tears: to(&self.trunk_tears),
            trunk_cracks_on: to(&self.trunk_cracks_on),
            trunk: to(&self.trunk),
            crown_lands: to(&self.crown_lands),
            branch_small: to(&self.branch_small),
            branch_large: to(&self.branch_large),
            on_earth: to(&self.on_earth),
            weight_lands: to(&self.weight_lands),
            hull_thud: to(&self.hull_thud),
            hull_clank: to(&self.hull_clank),
            masonry_dragged: to(&self.masonry_dragged),
            timber_dragged: to(&self.timber_dragged),
            rubble_light: to(&self.rubble_light),
            rubble_heavy: to(&self.rubble_heavy),
            crumble: to(&self.crumble),
            twigs: to(&self.twigs),
            bark: to(&self.bark),
            crackle: to(&self.crackle),
            crown: to(&self.crown),
            foliage: to(&self.foliage),
            hull_on_masonry: to(&self.hull_on_masonry),
            hull_on_timber: to(&self.hull_on_timber),
            shell_edge: to(&self.shell_edge),
            shell_body: to(&self.shell_body),
            shell_low: to(&self.shell_low),
            shell_clod: to(&self.shell_clod),
            earth_falls: to(&self.earth_falls),
        }
    }
}

/// `assets/sfx/clips.ron`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Register {
    #[expect(dead_code, reason = "scripts/sound-pack reads it")]
    commit: IgnoredAny,
    sha256: String,
    clips: Recordings<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    /// The clips' name in the pack, before the number of the take.
    file: String,
    takes: usize,
    #[expect(dead_code, reason = "a person reads what a clip was made from")]
    from: IgnoredAny,
}

fn register() -> &'static Register {
    static REGISTER: LazyLock<Register> = LazyLock::new(|| {
        from_shipped_str(
            "assets/sfx/clips.ron",
            include_str!("../../assets/sfx/clips.ron"),
        )
        .unwrap_or_else(|error| panic!("{error}; fix the register of the recordings"))
    });
    &REGISTER
}

/// The takes of one kind, of which none is heard twice running.
pub(super) struct Takes {
    clips: Vec<Handle<AudioSample>>,
    last: usize,
}

impl Takes {
    #[cfg(test)]
    pub(super) fn of(clips: Vec<Handle<AudioSample>>) -> Self {
        Self { clips, last: 0 }
    }

    pub(super) fn next(&mut self, rng: &mut ViewRng) -> Handle<AudioSample> {
        let others = self.clips.len() - 1;
        let step = 1 + rng.range(0.0, others as f32) as usize;
        self.last = (self.last + step.min(others)) % self.clips.len();
        self.clips[self.last].clone()
    }

    /// The first take, for a recording that is not played but read.
    pub(super) fn first(&self) -> &Handle<AudioSample> {
        &self.clips[0]
    }

    /// Every take in order, for what is made of them all.
    pub(super) fn all(&self) -> &[Handle<AudioSample>] {
        &self.clips
    }
}

pub(super) type Clips = Recordings<Takes>;

/// Names one kind of takes among [`Clips`].
pub(super) type Which = fn(&mut Clips) -> &mut Takes;

impl Clips {
    /// Every take in the register, as `clip` gives it by its name in the pack.
    pub(super) fn of(mut clip: impl FnMut(&str) -> Handle<AudioSample>) -> Self {
        register().clips.map(|Entry { file, takes, .. }| {
            assert!(*takes > 0, "assets/sfx/clips.ron: {file} has no take");
            Takes {
                clips: (1..=*takes)
                    .map(|take| clip(&format!("{file}{take}")))
                    .collect(),
                last: 0,
            }
        })
    }
}

/// `Bank` is still to be put together. A run nobody sits at has nothing to make it of.
pub(super) fn to_gather<Bank: Resource>(
    bank: Option<Res<Bank>>,
    unattended: Option<Res<Unattended>>,
) -> bool {
    bank.is_none() && (unattended.is_none() || super::output::tape::path().is_some())
}

/// A clip that ends as it starts.
pub(super) fn silence(samples: &mut Assets<AudioSample>) -> Handle<AudioSample> {
    samples.add(AudioSample::new(vec![vec![0.0_f32]], RATE))
}

/// Loads every clip before the first frame.
pub(super) fn load(
    unattended: Option<Res<Unattended>>,
    memory: Res<EmbeddedAssetRegistry>,
    server: Res<AssetServer>,
    mut samples: ResMut<Assets<AudioSample>>,
    mut required: ResMut<PresentationLoads>,
    mut commands: Commands,
) {
    if unattended.is_some() && super::output::tape::path().is_none() {
        let silence = silence(&mut samples);
        commands.insert_resource(Clips::of(|_| silence.clone()));
        return;
    }
    let mut pack = unpacked(&asset_root(), &register().sha256);
    let cuts = pack.remove(CUTS).expect(MADE);
    let cuts: Cuts = ron::de::from_bytes(&cuts)
        .unwrap_or_else(|error| panic!("{CUTS} of the sound pack: {error}"));
    commands.insert_resource(cuts);
    commands.insert_resource(required_of(pack, &memory, &server, &mut required));
}

/// Every take of the register out of `pack`, each of them required before play.
fn required_of(
    pack: BTreeMap<String, Vec<u8>>,
    memory: &EmbeddedAssetRegistry,
    server: &AssetServer,
    required: &mut PresentationLoads,
) -> Clips {
    for (name, clip) in pack {
        let path = format!("sound/{name}.ogg");
        memory.insert_asset(PathBuf::new(), Path::new(&path), clip);
    }
    Clips::of(|name| {
        let path = format!("embedded://sound/{name}.ogg");
        let clip = server.load(&path);
        required.0.push((path, clip.clone().untyped()));
        clip
    })
}

const MADE: &str = "scripts/sound-pack writes an index, an empty line, the clips and how the engines' \
                    were cut";

/// The files of the pack under `root`, which must have the sha256 `registered`: its script made it,
/// so past that nothing in it can be wrong.
fn unpacked(root: &Path, registered: &str) -> BTreeMap<String, Vec<u8>> {
    let pack = require_file(root, PACK, FETCHED);
    let found = sha256(&pack[..]).expect("reading memory does not fail");
    assert!(
        found == registered,
        "{}: {FETCHED}: these are another version's (sha256 {found}, and assets/sfx/clips.ron \
         registers {registered}) — run scripts/sound-pack",
        root.join(PACK).display()
    );
    let end = (pack.windows(2).position(|pair| pair == b"\n\n")).expect(MADE);
    let index = str::from_utf8(&pack[..end]).expect(MADE);
    let mut rest = &pack[end + 2..];
    (index.lines())
        .map(|line| {
            let (name, bytes) = line.split_once(' ').expect(MADE);
            let (file, after) = rest.split_at(bytes.parse().expect(MADE));
            rest = after;
            (name.to_owned(), file.to_vec())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::super::studio::Studio;
    use super::*;
    use crate::settings::ScratchDir;

    /// A pack as the script writes it, and its sha256.
    fn packed(root: &ScratchDir, pack: &[u8]) -> String {
        std::fs::create_dir_all(&root.dir).unwrap();
        std::fs::write(root.dir.join(PACK), pack).unwrap();
        sha256(pack).unwrap()
    }

    /// Each clip comes out as it went in. A mutant that is off by a byte hands the decoder the end
    /// of another clip.
    #[test]
    fn a_pack_gives_back_its_clips() {
        let root = ScratchDir::new("sound-pack");
        let sha256 = packed(&root, b"case1 3\nroom1 4\n\nabc\n\nde");
        assert_eq!(
            unpacked(&root.dir, &sha256),
            BTreeMap::from([
                ("case1".to_owned(), b"abc".to_vec()),
                ("room1".to_owned(), b"\n\nde".to_vec())
            ])
        );
    }

    /// A person who pulled a newer game and kept the old pack is told what to run, before they play
    /// with half its sounds.
    #[test]
    #[should_panic(expected = "run scripts/sound-pack")]
    fn another_versions_pack_is_refused() {
        let root = ScratchDir::new("sound-pack-old");
        packed(&root, b"case1 3\n\nabc");
        unpacked(&root.dir, &register().sha256);
    }

    /// A person's run on a pack whose every clip is `recording`, once the loading screen lets it play:
    /// whether each take can be heard.
    fn heard_after_loading(recording: &[u8]) -> Vec<bool> {
        let mut pack = BTreeMap::new();
        Clips::of(|name| {
            pack.insert(name.to_owned(), recording.to_vec());
            Handle::default()
        });
        let mut studio = Studio::new(0);
        let clips = (studio.app.world_mut())
            .run_system_once(
                move |memory: Res<EmbeddedAssetRegistry>,
                      server: Res<AssetServer>,
                      mut required: ResMut<PresentationLoads>| {
                    required_of(pack.clone(), &memory, &server, &mut required)
                },
            )
            .unwrap();
        studio.wait();
        let samples = studio.app.world().resource::<Assets<AudioSample>>();
        let mut heard = Vec::new();
        clips.map(|takes| heard.extend(takes.clips.iter().map(|clip| samples.contains(clip))));
        heard
    }

    /// Every recording holds the loading screen until it can be played. One it did not wait for
    /// would leave a gun silent at the first shot.
    #[test]
    fn the_loading_screen_waits_for_every_recording() {
        // Fixture: a tenth of a second of a tone.
        let heard = heard_after_loading(include_bytes!("fixture.ogg"));
        assert!(!heard.is_empty() && heard.iter().all(|heard| *heard));
    }

    /// A clip that cannot be read stops the game at its loading screen, by name, before the first
    /// shot needs it.
    #[test]
    #[should_panic(expected = "required asset `embedded://sound/click1.ogg` failed to load")]
    fn a_broken_clip_is_refused_while_loading() {
        heard_after_loading(b"not audio");
    }

    /// Players hear a gun all match: the same take twice running sounds like a machine.
    #[test]
    fn no_take_is_heard_twice_running() {
        let mut rng = ViewRng::seeded(1);
        let mut samples = Assets::<AudioSample>::default();
        let mut takes = Takes {
            clips: (0..3).map(|_| silence(&mut samples)).collect(),
            last: 0,
        };
        let heard: Vec<_> = (0..200).map(|_| takes.next(&mut rng)).collect();
        assert!(heard.windows(2).all(|pair| pair[0] != pair[1]));
        assert!(takes.clips.iter().all(|clip| heard.contains(clip)));
    }
}
