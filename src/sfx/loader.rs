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
use crate::battle_mode::Lineup;
use crate::kind::Kind;
use crate::own_guns::{Armed, Guns};
use crate::provenance::{Sourced, from_shipped_str};
use crate::sim_tick::{SimTick, TickSpan};
use crate::spec::{FireCycle, HeldIn};
use crate::tank::loading::{Breech, GunView, Shell, Way};
use crate::vfx::ViewRng;

pub(super) fn plugin(app: &mut App) {
    law();
    app.add_systems(Startup, check_loads)
        .add_systems(Update, work);
}

/// Refuse to start with a gun that is loaded before its loader could be heard to do it.
fn check_loads(lineup: Res<Lineup>) {
    for kind in lineup.kinds() {
        for weapon in kind.body().weapons() {
            if let FireCycle::Single(racks) = &weapon.fire_cycle
                && let Some(refused) = law().refused(racks.groups()[0].load.secs())
            {
                panic!(
                    "{}: its ready shells load too fast for assets/sfx/loader.ron: {refused}",
                    kind.file()
                );
            }
        }
    }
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
    fetch: Sourced<Vec<Beat>>,
    from_ready: Sourced<Vec<Beat>>,
    from_far: Sourced<Vec<Beat>>,
    into_the_gun: Sourced<Vec<Vec<Beat>>>,
    put_back: Sourced<Vec<Beat>>,
    refills: Sourced<Vec<Vec<Beat>>>,
    refill_level: Sourced<(f32, f32)>,
    drum: Sourced<Vec<Beat>>,
    bag: Sourced<Vec<Beat>>,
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

    /// What the law cannot play beside a gun whose ready shells take `load_s`, and why.
    fn refused(&self, load_s: f32) -> Option<String> {
        let (least, most) = self.refill_level.0;
        let (stray, stray_s) = (self.strays.0, self.strays_s.0);
        let numbers = [
            ("refill_level", least),
            ("refill_level", most),
            ("slams", self.slams.0),
            ("opens", self.opens.0),
            ("rack_full", self.rack_full.0),
            ("strays", stray),
            ("strays_s", stray_s),
        ];
        if let Some((field, _)) =
            (numbers.iter()).find(|(_, number)| !(number.is_finite() && *number >= 0.0))
        {
            return Some(format!("{field} must be 0 or more"));
        }
        if let Some(wrong) = self.hands.0.refused() {
            return Some(format!("hands: {wrong}"));
        }
        let shares = ([("fetch", &self.fetch.0), ("drum", &self.drum.0)].into_iter())
            .chain([("bag", &self.bag.0)])
            .chain(self.refills.0.iter().map(|way| ("refills", way)));
        let seconds = ([("from_ready", &self.from_ready.0)].into_iter())
            .chain([("from_far", &self.from_far.0)])
            .chain([("put_back", &self.put_back.0)])
            .chain((self.into_the_gun.0.iter()).map(|way| ("into_the_gun", way)));
        let wrong = |(name, beats, stray, end): (&str, &Vec<Beat>, f32, f32)| {
            let plays = |beat: &Beat| {
                (beat.when - stray > 0.0 && beat.when + stray < end)
                    && (beat.level.is_finite() && beat.level >= 0.0)
                    && (beat.speed.is_finite() && beat.speed > 0.0)
                    && (0.0..=1.0).contains(&beat.chance)
            };
            (beats.iter().position(|beat| !plays(beat))).map(|at| {
                format!(
                    "{name}, beat {}: it must fall inside its job, which ends at {end}, however \
                     far it strays, with a level of 0 or more, a speed above 0 and a chance from 0 to 1",
                    at + 1
                )
            })
        };
        if let Some(wrong) = (shares.map(|(name, beats)| (name, beats, stray, 1.0)))
            .chain(seconds.map(|(name, beats)| (name, beats, stray_s, load_s)))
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
        // The guns it plays beside are checked with the lineup.
        if let Some(refused) = law.refused(f32::INFINITY) {
            panic!("assets/sfx/loader.ron: {refused}; fix the loader's data");
        }
        law
    });
    &LAW
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Job {
    Shell(Shell),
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
    /// On its way back, as only a shell goes.
    back: bool,
    /// Taken out of the gun.
    was_in: bool,
}

fn stand(armed: &Armed) -> Vec<Stands> {
    let mut all = Vec::new();
    let share = |job, at| Stands {
        job,
        at,
        whole: 1.0,
        fetching: 0.0,
        back: false,
        was_in: false,
    };
    if let Some(gun) = armed.main_gun() {
        if let (
            GunView::Loading {
                progress, fetching, ..
            },
            Breech::Loading {
                shell, way, was_in, ..
            },
        ) = (gun.view.gun, gun.supply.breech())
        {
            let whole = gun.racks.groups()[0].load.secs() / (1.0 - fetching);
            all.push(Stands {
                job: Job::Shell(shell),
                at: progress * whole,
                whole,
                fetching: fetching * whole,
                back: way == Way::Out,
                was_in,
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
    stood: Stands,
    /// What there is to hear of it, by the measure of `stood.at`.
    beats: Vec<Beat>,
}

/// What stood a frame ago.
#[derive(Default)]
struct Before {
    /// Whose it was; `None` before anybody looked.
    tank: Option<Entity>,
    now: SimTick,
    works: Vec<Work>,
    /// Shells left to the main gun.
    left: u32,
    loads: Lately,
    refills: Lately,
}

impl Before {
    /// What is heard as the guns of `tank` come to stand as `armed` has them: a beat's `when` is in
    /// seconds from now.
    fn heard(
        &mut self,
        tank: Entity,
        armed: &Armed,
        held_in: Option<HeldIn>,
        rng: &mut ViewRng,
    ) -> Vec<(Job, Beat)> {
        // A player may come to a job halfway.
        let comes = self.tank != Some(tank);
        if comes {
            *self = Self {
                tank: Some(tank),
                now: armed.now,
                ..default()
            };
        }
        let main = armed.main_gun();
        let left: u32 = (main.iter().flat_map(|gun| gun.supply.left()))
            .map(|&kind| u32::from(kind))
            .sum();
        // A shell can be fired in the tick it is in, before anybody sees it there.
        let fired = !comes && left < self.left;
        let got_in = fired
            || (main.as_ref()).is_some_and(|gun| matches!(gun.view.gun, GunView::Loaded { .. }));
        let since = TickSpan::of(self.now.remaining_until(armed.now)).secs();
        (self.now, self.left) = (armed.now, left);

        let once = |does, when, level: &Sourced<f32>| Beat::from((when, does, level.0, 1.0, 1.0));
        let mut were = std::mem::take(&mut self.works);
        let mut heard = Vec::new();
        for now in stand(armed) {
            let goes_on = |was: &Work| {
                was.stood.job == now.job
                    && match now.job {
                        Job::Shell(_) => !fired,
                        // One that stands further back is the next.
                        Job::Refill | Job::Belt(_) => was.stood.at <= now.at,
                    }
            };
            let was = (were.iter().position(goes_on)).map(|at| were.swap_remove(at));
            let from = match &was {
                Some(was) => was.stood.at,
                None if comes => now.at,
                None if now.was_in => {
                    heard.push((now.job, once(Does::Open, 0.0, &law().opens)));
                    now.whole
                }
                None => 0.0,
            };
            let beats = match was {
                Some(was) if was.stood.back == now.back => was.beats,
                _ => self.beats(&now, held_in, rng),
            };
            let passed = |beat: &&Beat| {
                if now.back {
                    now.at <= beat.when && beat.when < from
                } else {
                    from < beat.when && beat.when <= now.at
                }
            };
            let at_once = |beat: &Beat| (now.job, Beat { when: 0.0, ..*beat });
            heard.extend(beats.iter().filter(passed).map(at_once));
            self.works.push(Work { stood: now, beats });
        }
        for Work { stood, beats } in were {
            if stood.job == Job::Refill
                && (main.as_ref())
                    .is_some_and(|gun| gun.supply.ready() == gun.racks.groups()[0].places)
            {
                heard.push((stood.job, once(Does::Full, 0.0, &law().rack_full)));
            }
            if !matches!(stood.job, Job::Shell(_)) {
                continue;
            }
            // The gun's state reaches a client ahead of the clock its progress is read at: the end
            // of the way is still to come, and keeps its measure at the full rate. By a part of that
            // lead a slower crew's comes early, and that of a way back, which is a faster one, late.
            let ahead = |when: f32| (when - stood.at) * if stood.back { -1.0 } else { 1.0 };
            if stood.back != got_in {
                let rest = beats.iter().filter(|beat| ahead(beat.when) > 0.0);
                heard.extend(rest.map(|beat| {
                    let when = (ahead(beat.when) - since).max(0.0);
                    (stood.job, Beat { when, ..*beat })
                }));
            }
            if got_in {
                let when = (ahead(stood.whole) - since).max(0.0);
                heard.push((stood.job, once(Does::Slam, when, &law().slams)));
            }
        }
        heard
    }

    /// One way to do a job, each time a little another.
    fn beats(&mut self, now: &Stands, held_in: Option<HeldIn>, rng: &mut ViewRng) -> Vec<Beat> {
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
            Job::Shell(_) => {
                let before_the_end: &dyn Fn(f32) -> f32 = &|left| now.whole - left;
                let far = now.fetching > 0.0;
                if far {
                    add(rng, &law.fetch.0, law.strays.0, &|share| {
                        share * now.fetching
                    });
                }
                if now.back {
                    add(rng, &law.put_back.0, law.strays_s.0, before_the_end);
                } else {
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
    let bore =
        (armed.main_gun()).map(|gun| gun.weapon.rounds[0].round.body.caliber / mix().gun.bore_m.0);
    for (job, beat) in before.heard(tank, &armed, held_in, &mut hands.rng) {
        let size = match job {
            Job::Shell(_) | Job::Refill => bore.expect("only a gun loaded by shells has these"),
            Job::Belt(_) => 1.0,
        };
        let (layer, takes) = beat.does.recorded();
        let mut voice = hands.voice(layer, takes, law().hands.0, size);
        voice.level *= beat.level;
        voice.speed *= beat.speed;
        voice.after_s = beat.when;
        hands.play(voice, sample_effects![around()]);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::super::studio::Studio;
    use super::*;
    use crate::WeaponClock;
    use crate::own_guns::GunFixture;
    use crate::sim_tick::seconds;
    use crate::tank::loading::ShellSupply;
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
            self.beats().iter().map(|beat| beat.does).collect()
        }

        fn beats(&mut self) -> Vec<Beat> {
            let armed = Armed {
                now: self.gun.now,
                weapons: vec![(&self.gun.weapon, &self.gun.gate.weapons[0])],
                spare: 0,
                quality: HashMap::default(),
            };
            let heard = (self.before).heard(Entity::PLACEHOLDER, &armed, None, &mut self.rng);
            heard.into_iter().map(|(_, beat)| beat).collect()
        }

        /// What is heard until `last` is, a frame coming every `frame` ticks of the crew's work;
        /// with `at_once`, the gun is fired in the tick it is ready.
        fn until(&mut self, last: Does, frame: u32, at_once: bool) -> Vec<Does> {
            let mut heard = self.look();
            // Fixture: longer than any shipped gun takes to load.
            for _ in 0..seconds(60) / frame {
                for _ in 0..frame {
                    self.gun.work(1, 1.0);
                    if at_once && self.gun.gate.weapons[0].chambered(self.gun.now).is_some() {
                        self.gun.fire();
                    }
                }
                heard.extend(self.look());
                if let Some(at) = heard.iter().position(|does| *does == last) {
                    heard.truncate(at + 1);
                    return heard;
                }
            }
            panic!("never heard {last:?}: {heard:?}");
        }

        /// What is heard until the turret is `done`, a frame coming every tick.
        fn work_until(&mut self, done: impl Fn(&Self) -> bool) -> Vec<Does> {
            let mut heard = Vec::new();
            // Fixture: longer than any one job of a shipped tank.
            for _ in 0..seconds(60) {
                if done(self) {
                    return heard;
                }
                self.gun.work(1, 1.0);
                heard.extend(self.look());
            }
            panic!("never done: {heard:?}");
        }

        fn supply(&self) -> &ShellSupply {
            self.gun.seen(1.0, true).supply
        }
    }

    /// A gun with a shell in every place, so that there are some to move up.
    fn laden() -> GunFixture {
        let mut gun = GunFixture::new();
        let mut load = vec![0; gun.weapon.rounds.len()];
        load[0] = (gun.racks().groups().iter())
            .map(|group| group.places)
            .sum();
        gun.gate.weapons = vec![WeaponGateState::stowed(&gun.weapon.fire_cycle, &load)];
        gun
    }

    fn count(heard: &[Does], does: Does) -> usize {
        heard.iter().filter(|heard| **heard == does).count()
    }

    /// Whether `heard` is `list`, but for what is not heard every time.
    fn is(heard: &[Does], list: &[Beat]) -> bool {
        let all = |does| list.iter().filter(move |beat| beat.does == does);
        let sure = |does| all(does).filter(|beat| beat.chance == 1.0).count();
        (heard.iter()).all(|does| count(heard, *does) <= all(*does).count())
            && (list.iter()).all(|beat| count(heard, beat.does) >= sure(beat.does))
    }

    /// Whether `heard` is a ready shell going into the gun, whole and nothing else.
    fn is_a_load(heard: &[Does]) -> bool {
        let Some((Does::Slam, heard)) = heard.split_last() else {
            return false;
        };
        (law().into_the_gun.0.iter()).any(|way| is(heard, &[&law().from_ready.0[..], way].concat()))
    }

    /// A load is a whole at any frame rate, also for a player who fires in the tick the gun is
    /// ready, whom nobody ever shows the shell in it. Mutants: a beat heard again on the next frame,
    /// one lost between two, those of the last frame lost, the next load taken for this one going
    /// back.
    #[test]
    fn a_load_is_heard_whole() {
        for (frame, at_once) in [(1, false), (1, true), (16, false), (16, true)] {
            let mut turret = Turret::new(GunFixture::new());
            turret.gun.fire();
            let heard = turret.until(Does::Slam, frame, at_once);
            assert!(is_a_load(&heard), "{frame} {at_once}: {heard:?}");
        }
    }

    /// A client's clock stands before the tick a shell got in at, when it hears of it. The end of
    /// the push keeps its measure: rim and breech at one moment were one bang. Mutant: the rest
    /// played as it is heard of.
    #[test]
    fn the_end_of_a_load_keeps_its_measure() {
        let mut turret = Turret::new(GunFixture::new());
        turret.gun.fire();
        let load = turret.gun.racks().groups()[0].load;
        turret.gun.work(load.raw() - 4, 1.0); // Fixture: four ticks ahead.
        turret.look();
        let seen_at = turret.gun.now;
        turret.gun.work(4, 1.0);
        turret.gun.now = seen_at;
        let slam = *turret.beats().last().expect("it got in");
        assert_eq!(slam.does, Does::Slam);
        assert!(
            (slam.when - TickSpan::of(4).secs()).abs() < 1e-3,
            "{}",
            slam.when
        );
    }

    /// A player who changes the shell hears the one in the gun come out and be put away before the
    /// other comes. Mutants: a load that goes on sounding forward, a breech that closes on nothing,
    /// the reaching for a shell that lay ready.
    #[test]
    fn a_shell_taken_out_is_heard_to_go_back() {
        let mut turret = Turret::new(GunFixture::new());
        for _ in 0..2 {
            turret.gun.pick(1);
        }
        let mut back = turret.look();
        let shell = |turret: &Turret| match turret.supply().breech() {
            Breech::Loading { shell, .. } => shell,
            Breech::Loaded { .. } | Breech::Empty => panic!("a shell is in hand"),
        };
        let first = shell(&turret);
        back.extend(turret.work_until(|turret| shell(turret) != first));
        assert_eq!(back.remove(0), Does::Open);
        assert!(is(&back, &law().put_back.0), "{back:?}");
        let heard = turret.until(Does::Slam, 1, false);
        assert!(is_a_load(&heard), "{heard:?}");
    }

    /// The last shell moved up says by its sound that the ready places are full: a player need not
    /// look. Mutants: said for every shell, or for a refill that a shot broke off.
    #[test]
    fn a_full_rack_is_heard_once() {
        let mut turret = Turret::new(laden());
        let mut heard = Vec::new();
        for _ in 0..3 {
            turret.gun.fire();
            heard.extend(turret.until(Does::Slam, 1, false));
        }
        heard.extend(turret.work_until(|turret| turret.supply().refilling()));
        turret.gun.work(1, 1.0);
        heard.extend(turret.look());
        turret.gun.fire();
        // Fixture: long enough to move every shell up, and to hear that no more is said.
        for _ in 0..seconds(120) {
            turret.gun.work(1, 1.0);
            heard.extend(turret.look());
        }
        assert_eq!(
            turret.supply().ready(),
            turret.gun.racks().groups()[0].places
        );
        assert_eq!(count(&heard, Does::Slam), 4);
        assert_eq!(count(&heard, Does::Full), 1);
    }

    /// A job is heard from where it stands. Mutants: what is done already played at once when a crew
    /// goes on after nobody could, or when a player comes to a tank whose crew is at it.
    #[test]
    fn what_is_done_already_is_not_heard_again() {
        let mut turret = Turret::new(laden());
        turret.gun.fire();
        turret.until(Does::Slam, 1, false);
        let last =
            (law().refills.0.iter().flatten()).fold(0.0, |last: f32, beat| last.max(beat.when));
        let over = last + law().strays.0;
        let mut heard = turret.work_until(|turret| {
            let refill = turret.gun.seen(1.0, true).view.refill;
            refill.is_some_and(|refilling| refilling.progress >= over)
        });
        turret.gun.work(1, 0.0);
        heard.extend(turret.look());
        turret.gun.work(1, 1.0);
        heard.extend(turret.look());
        let refills = &law().refills.0;
        assert!(refills.iter().any(|way| is(&heard, way)), "{heard:?}");

        turret.before = Before::default();
        assert_eq!(turret.look(), []);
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
        assert_eq!(law().refused(f32::INFINITY), None);
        let broken: [(&str, fn(&mut Law)); 8] = [
            ("hands", |law| law.hands.0.wanders = 1.0),
            ("strays_s", |law| law.strays_s = Sourced(-1.0)),
            ("fetch", |law| law.fetch.0[0].when = 0.0),
            ("bag", |law| law.bag.0[0].when = 1.0),
            ("refills", |law| law.refills.0[3][0].speed = 0.0),
            ("into_the_gun", |law| law.into_the_gun.0[1][2].chance = 1.5),
            ("slams", |law| law.slams = Sourced(f32::NAN)),
            ("not_again_within", |law| {
                law.refills.0.truncate(law.not_again_within.0)
            }),
        ];
        for (names, spoil) in broken {
            let mut law = Law::shipped();
            spoil(&mut law);
            let why = (law.refused(f32::INFINITY)).unwrap_or_else(|| panic!("{names}: accepted"));
            assert!(why.contains(names), "{names}: {why}");
        }
        // A gun loaded in no time leaves the loader none to be heard in.
        assert!(law().refused(0.0).is_some());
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
            // Fixture: longer than any shipped gun takes to load.
            (0..seconds(30)).any(|_| {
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
