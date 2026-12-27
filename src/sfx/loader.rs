//! The player's own loader at work: a shell into the gun or back out of it, shells moved up while
//! nothing is urgent, a machine gun's next belt. `assets/sfx/loader.ron` says what is heard and
//! when; which job it is and how far it has come are the gun's ([`crate::own_guns`]).
//!
//! A job is heard by how much of it is done, never by a clock: a crew that serves it slowly sounds
//! slow, one called away falls silent, and a load undone is heard to go back.

use std::sync::LazyLock;

use bevy::prelude::*;
use bevy_seedling::prelude::sample_effects;
use serde::Deserialize;

use super::clips::{Clips, Takes};
use super::graph::{Layer, around};
use super::gun::Hands;
use super::mix::{Piece, mix};
use crate::kind::Kind;
use crate::own_guns::{Armed, Guns};
use crate::provenance::{Sourced, from_shipped_str};
use crate::spec::HeldIn;
use crate::tank::loading::GunView;
use crate::vfx::ViewRng;

pub(super) fn plugin(app: &mut App) {
    law();
    app.add_systems(Update, work);
}

/// What a pair of hands does that is heard.
#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
enum Does {
    Cloth,
    Nose,
    Palm,
    Shove,
    Scrape,
    Rim,
    Slam,
    Open,
    Breath,
    Grab,
    Boot,
    Unclip,
    Clip,
    Set,
    Full,
    Fiddle,
    Knock,
    GunOff,
    GunOn,
    GunBelt,
    GunCover,
    GunCock,
}

impl Does {
    fn recorded(self) -> (Layer, fn(&mut Clips) -> &mut Takes) {
        match self {
            Self::Cloth => (Layer::Loader, |clips| &mut clips.cloth),
            Self::Nose => (Layer::Loader, |clips| &mut clips.nose),
            Self::Palm => (Layer::Loader, |clips| &mut clips.palm),
            Self::Shove => (Layer::Loader, |clips| &mut clips.shove),
            Self::Scrape => (Layer::Loader, |clips| &mut clips.scrape),
            Self::Rim => (Layer::Breech, |clips| &mut clips.rim),
            Self::Slam => (Layer::Breech, |clips| &mut clips.breech_shut),
            Self::Open => (Layer::Breech, |clips| &mut clips.breech_open),
            Self::Breath => (Layer::Loader, |clips| &mut clips.breath),
            Self::Grab => (Layer::Case, |clips| &mut clips.grab),
            Self::Boot => (Layer::Loader, |clips| &mut clips.boot),
            Self::Unclip => (Layer::Loader, |clips| &mut clips.unclip),
            Self::Clip => (Layer::Loader, |clips| &mut clips.clip),
            Self::Set => (Layer::Loader, |clips| &mut clips.set_down),
            Self::Full => (Layer::Loader, |clips| &mut clips.rack_full),
            Self::Fiddle => (Layer::Loader, |clips| &mut clips.fiddle),
            Self::Knock => (Layer::Loader, |clips| &mut clips.knock),
            Self::GunOff => (Layer::Loader, |clips| &mut clips.belt_off),
            Self::GunOn => (Layer::Loader, |clips| &mut clips.belt_on),
            Self::GunBelt => (Layer::Loader, |clips| &mut clips.belt_laid),
            Self::GunCover => (Layer::Loader, |clips| &mut clips.gun_cover),
            Self::GunCock => (Layer::Loader, |clips| &mut clips.gun_cocked),
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(from = "(f32, Does, f32, f32, f32)")]
struct Beat {
    /// Each list says from where.
    when: f32,
    does: Does,
    level: f32,
    speed: f32,
    /// How often it is heard at all, 0 to 1.
    chance: f32,
}

impl From<(f32, Does, f32, f32, f32)> for Beat {
    fn from((when, does, level, speed, chance): (f32, Does, f32, f32, f32)) -> Self {
        Self {
            when,
            does,
            level,
            speed,
            chance,
        }
    }
}

/// `assets/sfx/loader.ron`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Law {
    hands: Sourced<Piece>,
    strays_s: Sourced<f32>,
    strays: Sourced<f32>,
    not_again_within: Sourced<usize>,
    /// By shares of the reaching.
    fetch: Sourced<Vec<Beat>>,
    /// By the seconds left until the shell is in the gun.
    from_ready: Sourced<Vec<Beat>>,
    from_far: Sourced<Vec<Beat>>,
    into_the_gun: Sourced<Vec<Vec<Beat>>>,
    put_back: Sourced<Vec<Beat>>,
    /// By shares of the job.
    refills: Sourced<Vec<Vec<Beat>>>,
    refill_level: Sourced<(f32, f32)>,
    drum: Sourced<Vec<Beat>>,
    bag: Sourced<Vec<Beat>>,
    /// How loud each of these is.
    slams: Sourced<f32>,
    opens: Sourced<f32>,
    rack_full: Sourced<f32>,
}

impl Law {
    fn shipped() -> Self {
        from_shipped_str(
            "assets/sfx/loader.ron",
            include_str!("../../assets/sfx/loader.ron"),
        )
        .unwrap_or_else(|error| panic!("{error}; fix the loader's data"))
    }

    /// The first list the law cannot play, and why.
    fn refused(&self) -> Option<String> {
        let (least, most) = self.refill_level.0;
        let levels = [least, most, self.slams.0, self.opens.0, self.rack_full.0];
        if !levels
            .iter()
            .all(|level| level.is_finite() && *level >= 0.0)
        {
            return Some("a level must be 0 or more".into());
        }
        if !self.hands.0.sounds() {
            return Some("hands: a piece needs finite numbers and `wanders` under 1".into());
        }
        let shares = ([("fetch", &self.fetch.0), ("drum", &self.drum.0)].into_iter())
            .chain([("bag", &self.bag.0)])
            .chain(self.refills.0.iter().map(|way| ("refills", way)));
        let seconds = ([("from_ready", &self.from_ready.0)].into_iter())
            .chain([("from_far", &self.from_far.0)])
            .chain([("put_back", &self.put_back.0)])
            .chain((self.into_the_gun.0.iter()).map(|way| ("into_the_gun", way)));
        let (stray, stray_s) = (self.strays.0, self.strays_s.0);
        let wrong = |(name, beats, stray, end): (&str, &Vec<Beat>, f32, f32)| {
            let plays = |beat: &Beat| {
                stray >= 0.0
                    && (beat.when - stray > 0.0 && beat.when + stray < end)
                    && (beat.level.is_finite() && beat.level >= 0.0)
                    && (beat.speed.is_finite() && beat.speed > 0.0)
                    && (0.0..=1.0).contains(&beat.chance)
            };
            (beats.iter().position(|beat| !plays(beat))).map(|at| {
                format!(
                    "{name}, beat {}: it must fall inside its job however far it strays, with a \
                     level of 0 or more, a speed above 0 and a chance from 0 to 1",
                    at + 1
                )
            })
        };
        if let Some(wrong) = (shares.map(|(name, beats)| (name, beats, stray, 1.0)))
            .chain(seconds.map(|(name, beats)| (name, beats, stray_s, f32::INFINITY)))
            .find_map(wrong)
        {
            return Some(wrong);
        }
        ([&self.refills.0, &self.into_the_gun.0].iter())
            .any(|ways| ways.len() <= self.not_again_within.0)
            .then(|| "`refills` and `into_the_gun` need more ways than `not_again_within`".into())
    }
}

fn law() -> &'static Law {
    static LAW: LazyLock<Law> = LazyLock::new(|| {
        let law = Law::shipped();
        if let Some(refused) = law.refused() {
            panic!("assets/sfx/loader.ron: {refused}; fix the loader's data");
        }
        law
    });
    &LAW
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Job {
    Shell,
    Refill,
    /// Of the gun in this place among the belt-fed ones.
    Belt(usize),
}

/// A job as it stands.
#[derive(Clone, Copy)]
struct Stands {
    job: Job,
    /// How far it has come, of `whole`: a shell's way in seconds at the full rate, the others in
    /// shares.
    at: f32,
    whole: f32,
    /// The first part of the way, which a ready shell does not have.
    fetching: f32,
}

fn stand(armed: &Armed) -> Vec<Stands> {
    let mut all = Vec::new();
    let share = |job, at| Stands {
        job,
        at,
        whole: 1.0,
        fetching: 0.0,
    };
    if let Some(gun) = armed.main_gun() {
        if let GunView::Loading {
            progress, fetching, ..
        } = gun.view.gun
        {
            let whole = gun.racks.groups()[0].load.secs() / (1.0 - fetching);
            all.push(Stands {
                job: Job::Shell,
                at: progress * whole,
                whole,
                fetching: fetching * whole,
            });
        }
        all.extend((gun.view.refill).map(|refilling| share(Job::Refill, refilling.progress)));
    }
    let belts = armed.belts().enumerate();
    all.extend(belts.filter_map(|(at, belt)| Some(share(Job::Belt(at), belt.change?))));
    all
}

/// A job somebody is at.
struct Work {
    job: Job,
    at: f32,
    back: bool,
    /// What there is to hear of it, by the measure of `at`.
    beats: Vec<Beat>,
}

/// What stood a frame ago.
#[derive(Default)]
struct Before {
    works: Vec<Work>,
    loaded: bool,
    loads: Lately,
    refills: Lately,
}

impl Before {
    /// What is heard as the guns come to stand as `armed` has them.
    fn heard(
        &mut self,
        armed: &Armed,
        held_in: Option<HeldIn>,
        rng: &mut ViewRng,
    ) -> Vec<(Job, Beat)> {
        let main = armed.main_gun();
        let loaded =
            (main.as_ref()).is_some_and(|gun| matches!(gun.view.gun, GunView::Loaded { .. }));
        let mut were = std::mem::take(&mut self.works);
        let mut heard = Vec::new();
        let once = |does, level: &Sourced<f32>| Beat::from((0.0, does, level.0, 1.0, 1.0));
        for now in stand(armed) {
            let job = now.job;
            let was = (were.iter().position(|work| work.job == job)).map(|at| were.swap_remove(at));
            let work = match was {
                Some(was) if now.at == was.at || (now.at < was.at) == was.back => was,
                Some(was) if job == Job::Shell => Work {
                    back: !was.back,
                    beats: self.beats(&now, !was.back, held_in, rng),
                    ..was
                },
                // Only a shell goes back: this is the next one.
                Some(_) => Work {
                    job,
                    at: 0.0,
                    back: false,
                    beats: self.beats(&now, false, held_in, rng),
                },
                // Heard from where it stands: a player may come to it halfway.
                None => {
                    if job == Job::Shell && self.loaded && now.at > 0.5 * now.whole {
                        heard.push((job, once(Does::Open, &law().opens)));
                    }
                    Work {
                        job,
                        at: now.at,
                        back: false,
                        beats: self.beats(&now, false, held_in, rng),
                    }
                }
            };
            let passed = |beat: &&Beat| {
                (work.at < beat.when && beat.when <= now.at)
                    || (now.at <= beat.when && beat.when < work.at)
            };
            heard.extend(work.beats.iter().filter(passed).map(|beat| (job, *beat)));
            self.works.push(Work { at: now.at, ..work });
        }
        let ended = |job| were.iter().find(|work| work.job == job);
        if let Some(work) = ended(Job::Shell)
            && loaded
        {
            let rest = work.beats.iter().filter(|beat| beat.when > work.at);
            heard.extend(rest.map(|beat| (Job::Shell, *beat)));
            heard.push((Job::Shell, once(Does::Slam, &law().slams)));
        }
        if ended(Job::Refill).is_some()
            && main.is_some_and(|gun| gun.supply.ready() == gun.racks.groups()[0].places)
        {
            heard.push((Job::Refill, once(Does::Full, &law().rack_full)));
        }
        self.loaded = loaded;
        heard
    }

    /// One way to do a job, each time a little another.
    fn beats(
        &mut self,
        now: &Stands,
        back: bool,
        held_in: Option<HeldIn>,
        rng: &mut ViewRng,
    ) -> Vec<Beat> {
        let law = law();
        let mut beats = Vec::new();
        let mut add = |rng: &mut ViewRng, list: &[Beat], stray: f32, at: &dyn Fn(f32) -> f32| {
            for beat in list {
                let when = at(beat.when + rng.range(-stray, stray));
                if rng.next_f32() < beat.chance {
                    beats.push(Beat { when, ..*beat });
                }
            }
        };
        let share: &dyn Fn(f32) -> f32 = &|share| share;
        match now.job {
            Job::Shell => {
                let before_the_end: &dyn Fn(f32) -> f32 = &|left| now.whole - left;
                add(rng, &law.fetch.0, law.strays.0, &|share| {
                    share * now.fetching
                });
                if back {
                    add(rng, &law.put_back.0, law.strays_s.0, before_the_end);
                } else {
                    let far = now.fetching > 0.0;
                    let comes = if far { &law.from_far } else { &law.from_ready };
                    add(rng, &comes.0, law.strays_s.0, before_the_end);
                    let way = self.loads.another(&law.into_the_gun.0, rng);
                    add(rng, way, law.strays_s.0, before_the_end);
                }
            }
            Job::Refill => {
                let way = self.refills.another(&law.refills.0, rng);
                add(rng, way, law.strays.0, share);
                let (least, most) = law.refill_level.0;
                let level = rng.range(least, most);
                for beat in &mut beats {
                    beat.level *= level;
                }
            }
            Job::Belt(_) => {
                let list = match held_in.expect("a gun fed from belts has the tank's belts") {
                    HeldIn::Drum => &law.drum,
                    HeldIn::Bag => &law.bag,
                };
                add(rng, &list.0, law.strays.0, share);
            }
        }
        beats
    }
}

/// The ways a job was done the last times, the latest first.
#[derive(Default)]
struct Lately(Vec<usize>);

impl Lately {
    /// One of `ways` that is none of them.
    fn another<'a>(&mut self, ways: &'a [Vec<Beat>], rng: &mut ViewRng) -> &'a [Beat] {
        let free: Vec<_> = (0..ways.len())
            .filter(|way| !self.0.contains(way))
            .collect();
        let way = free[rng.range(0.0, free.len() as f32) as usize];
        self.0.insert(0, way);
        self.0.truncate(law().not_again_within.0);
        &ways[way]
    }
}

fn work(guns: Guns, kinds: Query<&Kind>, mut before: Local<Before>, mut hands: Hands) {
    let Some(((tank, _), armed)) = guns.tank().zip(guns.armed()) else {
        *before = Before::default(); // Between two lives.
        return;
    };
    let sheet = (kinds.get(tank).expect("every tank is of a kind")).sheet();
    let held_in = sheet.belts.as_ref().map(|belts| belts.held_in.0);
    let bore = armed.main_gun().map_or(1.0, |gun| {
        gun.weapon.rounds[0].round.body.caliber / mix().gun.bore_m.0
    });
    for (job, beat) in before.heard(&armed, held_in, &mut hands.rng) {
        let size = match job {
            Job::Shell | Job::Refill => bore,
            Job::Belt(_) => 1.0,
        };
        let (layer, takes) = beat.does.recorded();
        let mut voice = hands.voice(layer, takes, law().hands.0, size);
        voice.level *= beat.level;
        voice.speed *= beat.speed;
        hands.play(voice, sample_effects![around()]);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::super::studio::Studio;
    use super::*;
    use crate::WeaponClock;
    use crate::battle_mode::Lineup;
    use crate::own_guns::GunFixture;
    use crate::sim_tick::{TickSpan, seconds};
    use crate::spec::FireCycle;
    use crate::tank::{Controlled, TankRoot, Weapon, WeaponGate, WeaponGateState, WeaponIndex};

    /// A gun, and somebody who has been listening to its loader.
    struct Turret {
        gun: GunFixture,
        before: Before,
        rng: ViewRng,
    }

    impl Turret {
        fn new(gun: GunFixture) -> Self {
            let mut turret = Self {
                gun,
                before: Before::default(),
                rng: ViewRng::seeded(3),
            };
            turret.look();
            turret
        }

        fn look(&mut self) -> Vec<Does> {
            let armed = Armed {
                now: self.gun.now,
                weapons: vec![(&self.gun.weapon, &self.gun.gate.weapons[0])],
                spare: 0,
                quality: HashMap::default(),
            };
            let heard = self.before.heard(&armed, None, &mut self.rng);
            heard.into_iter().map(|(_, beat)| beat.does).collect()
        }

        /// What is heard while the crew works for `ticks`, a frame coming every `frame` of them.
        fn listen(&mut self, ticks: u32, frame: u32) -> Vec<Does> {
            let mut heard = self.look();
            for _ in 0..ticks / frame {
                self.gun.work(frame, 1.0);
                heard.extend(self.look());
            }
            heard
        }

        /// How far the shell in hand has come.
        fn progress(&self) -> Option<f32> {
            match self.gun.seen(1.0, true).view.gun {
                GunView::Loading { progress, .. } => Some(progress),
                GunView::Loaded { .. } | GunView::Empty => None,
            }
        }
    }

    /// Fixture: longer than any shipped gun takes to load.
    const A_LOAD: u32 = seconds(30);

    fn count(heard: &[Does], does: Does) -> usize {
        heard.iter().filter(|heard| **heard == does).count()
    }

    /// A load is a whole at any frame rate, and the breech closes on it last. Mutants: a beat heard
    /// again on the next frame, one lost between two, those of the last frame lost as the load ends.
    #[test]
    fn a_load_sounds_the_same_at_any_frame_rate() {
        let heard = |frame| {
            let mut turret = Turret::new(GunFixture::new());
            turret.gun.fire();
            turret.listen(A_LOAD, frame)
        };
        let every = heard(1);
        assert_eq!(every, heard(5));
        assert_eq!(every.last(), Some(&Does::Slam));
        assert_eq!(count(&every, Does::Slam), 1);
        assert!(every.contains(&Does::Shove) && every.contains(&Does::Rim));
    }

    /// A player who changes the shell hears the one in hand go back before the other comes. Mutants:
    /// a load that goes on sounding forward, a breech that closes on nothing.
    #[test]
    fn a_load_undone_is_heard_to_go_back() {
        let mut turret = Turret::new(GunFixture::new());
        turret.gun.fire();
        while turret.progress().expect("the load goes on") < 0.95 {
            turret.listen(1, 1);
        }
        turret.gun.pick(1);
        let (mut back, mut stood) = (Vec::new(), 1.0);
        while let Some(stands) = turret.progress()
            && stands <= stood
        {
            stood = stands;
            back.extend(turret.listen(1, 1));
        }
        let forward = [Does::Shove, Does::Rim, Does::Slam];
        assert!(!forward.iter().any(|does| back.contains(does)), "{back:?}");
        assert!(back.contains(&Does::Set), "{back:?}");
        assert_eq!(count(&turret.listen(A_LOAD, 1), Does::Slam), 1);
    }

    /// The last shell moved up says by its sound that the ready places are full, once: a player
    /// need not look. Mutants: said for every shell, or for a refill that a shot broke off.
    #[test]
    fn a_full_rack_is_heard_once() {
        let mut gun = GunFixture::new();
        let racks = gun.racks();
        assert!(
            racks.refill().is_some(),
            "the fixture's gun has a further rack"
        );
        let mut load = vec![0; gun.weapon.rounds.len()];
        load[0] = racks.groups().iter().map(|group| group.places).sum();
        gun.gate.weapons = vec![WeaponGateState::stowed(&gun.weapon.fire_cycle, &load)];
        let mut turret = Turret::new(gun);
        for _ in 0..2 {
            turret.gun.fire();
            let heard = turret.listen(A_LOAD, 1);
            assert_eq!(count(&heard, Does::Slam), 1);
        }
        turret.gun.fire();
        // Fixture: long enough to move every shell up.
        assert_eq!(count(&turret.listen(seconds(600), 1), Does::Full), 1);
    }

    /// The owner heard the same refill come round too often. A mutant that forgets the last ways.
    #[test]
    fn no_way_comes_again_too_soon() {
        let (ways, mut lately) = (&law().refills.0, Lately::default());
        let mut rng = ViewRng::seeded(1);
        let picks: Vec<_> = (0..300)
            .map(|_| lately.another(ways, &mut rng).as_ptr())
            .collect();
        for run in picks.windows(law().not_again_within.0 + 1) {
            assert!(!run[1..].contains(&run[0]));
        }
        assert!(ways.iter().all(|way| picks.contains(&way.as_ptr())));
    }

    /// A beat outside its job is never heard, and one that is no number breaks the sound for good:
    /// the game says so before it starts.
    #[test]
    fn beats_that_cannot_be_played_are_refused() {
        assert_eq!(law().refused(), None);
        let broken: [(&str, fn(&mut Law)); 7] = [
            ("from_ready", |law| law.strays_s = Sourced(-1.0)),
            ("fetch", |law| law.fetch.0[0].when = 0.0),
            ("bag", |law| law.bag.0[0].when = 1.0),
            ("refills", |law| law.refills.0[3][0].speed = 0.0),
            ("into_the_gun", |law| law.into_the_gun.0[1][2].chance = 1.5),
            ("level", |law| law.slams = Sourced(f32::NAN)),
            ("not_again_within", |law| law.refills.0.truncate(3)),
        ];
        for (names, spoil) in broken {
            let mut law = Law::shipped();
            spoil(&mut law);
            let why = law.refused().unwrap_or_else(|| panic!("{names}: accepted"));
            assert!(why.contains(names), "{names}: {why}");
        }
    }

    /// The shipped layer plays the work of the player's own loader, and of nobody else's.
    #[test]
    fn only_the_players_own_loader_is_heard() {
        let heard = |own: bool| {
            let mut studio = Studio::sounding(0);
            let world = studio.app.world_mut();
            let kind = (world.resource::<Lineup>().kinds())
                .next()
                .expect("the studio's lineup fields a kind")
                .share();
            let tank = kind.spawn(&mut world.commands(), GlobalTransform::IDENTITY);
            world.flush();
            if own {
                world.entity_mut(tank).insert(Controlled);
            }
            let mut gate = (world.get::<WeaponGate>(tank).expect("it is armed")).clone();
            for (weapon, slot, root) in
                (world.query::<(&Weapon, &WeaponIndex, &TankRoot)>()).iter(world)
            {
                if root.0 == tank && matches!(weapon.fire_cycle, FireCycle::Single(_)) {
                    let now = world.resource::<WeaponClock>().0;
                    gate.weapons[slot.0] = gate.weapons[slot.0].fired(weapon, now, |_| 1.0);
                }
            }
            world.entity_mut(tank).insert(gate);
            (0..A_LOAD).any(|_| {
                let mut clock = studio.app.world_mut().resource_mut::<WeaponClock>();
                clock.0 = clock.0.after(TickSpan::ONE);
                studio.app.update();
                let world = studio.app.world_mut();
                (world.query::<&Layer>().iter(world)).any(|layer| *layer == Layer::Loader)
            })
        };
        assert!(heard(true) && !heard(false));
    }
}
