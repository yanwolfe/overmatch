//! What of a break is heard, and how large: the types of its numbers in the mix, and which of what
//! happens is a sound of its own.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use serde::Deserialize;

use super::super::clips::{Clips, Takes, Which};
use super::super::mix::{BySeat, mix};
use super::super::synth::FASTEST;
use crate::checked::{Amount, Finite, Part, Positive, Share};
use crate::keyed_map::KeyedMap;
use crate::provenance::Sourced;

/// Resolution: contacts of a kind this near each other, in one step or the next, are one sound, m.
const REACH_M: f32 = 3.0;

/// How many beds there are ([`Bed`]).
pub(in crate::sfx) const BEDS: usize = 20;

/// What a substance sounds like as it breaks.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::sfx) enum Stuff {
    Masonry,
    Timber,
    GreenTimber,
}

/// The one law of everything that breaks ([`super`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::sfx) struct BreakingMix {
    /// By the name of the substance.
    pub stuff: KeyedMap<Sourced<Stuff>>,
    /// The energy of a sound of size 1; the size is the cube root of it.
    pub joules: Sourced<Positive>,
    pub near_m: Sourced<Positive>,
    pub far_falls: Sourced<Positive>,
    pub strays_db: Sourced<Amount>,
    pub wanders: Sourced<Part>,
    /// Of a low shelf over all of it: dB, and the note at which half of that is reached.
    pub low_shelf: Sourced<(Finite, Positive)>,
    /// Of masonry, of timber, of green timber.
    pub opens: Sourced<[Crash; 3]>,
    pub splits_on: Sourced<SplitsOn>,
    /// Of masonry, of timber. A tree that creaks before it goes is heard to split.
    pub creaks: Sourced<[Crash; 2]>,
    pub pierces: Sourced<Crash>,
    pub thrown_out: Sourced<Crash>,
    pub strikes: Sourced<Crash>,
    pub strikes_own_hull: Sourced<Crash>,
    pub sizes: Sourced<Sizes>,
    pub earth: Sourced<Crash>,
    /// A piece's own sound on soft ground: dB, and the highest note.
    pub on_earth: Sourced<(Finite, Positive)>,
    pub weight: Sourced<Crash>,
    pub thud: Sourced<Crash>,
    pub clank: Sourced<Crash>,
    pub crown: Sourced<Crash>,
    pub snaps: Sourced<Crash>,
    /// What breaks a dragged tree's branches, and the branches of one under the belts.
    pub snaps_by: Sourced<[SnapsBy; 2]>,
    /// What is struck again is a blow of its own if it is this many times as strong as what went on
    /// there just before, which fades in so many seconds: at a hull, and anywhere else. What is not is
    /// the grinding between the blows, or the rubble coming down.
    pub pushed_anew: Sourced<(Positive, Positive)>,
    pub lands_anew: Sourced<(Positive, Positive)>,
    pub ram_heard: Sourced<Share>,
    pub rubble_costs: Sourced<Share>,
    pub beds: Sourced<[Bed; BEDS]>,
}

/// A recording of a break, by the energy that makes it.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(in crate::sfx) struct Crash {
    /// Less than this many joules make none.
    from_j: Amount,
    /// At size 1.
    pub seats: BySeat,
    /// The level grows as the size to this power, and the speed falls as the size to that.
    grows: Amount,
    speed: Positive,
    deepens: Amount,
}

/// What a green trunk does after it has cracked: it tears, and cracks on at growing gaps.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::sfx) struct SplitsOn {
    pub tears: Crash,
    pub tears_after_s: Amount,
    pub cracks: Crash,
    /// How many, over how long, of next to nothing and from `whole_j` on.
    pub how_many: (Positive, Positive),
    pub over_s: (Positive, Positive),
    pub whole_j: Positive,
    /// The gaps between them grow as time to this power.
    pub gaps_grow: Positive,
    /// The last is up to this many dB softer, and higher by this share.
    pub falls_db: Amount,
    pub quickens: Amount,
}

/// The energies, J, from which on the next larger recordings are played.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::sfx) struct Sizes {
    pub masonry: [Positive; 3],
    pub timber: [Positive; 2],
    pub green_timber: [Positive; 2],
    /// How long one recording of a whole wall keeps the next from starting, and how loud the large
    /// one that goes with it is, dB.
    pub wall_rests_s: Amount,
    pub with_a_wall_db: Finite,
    /// Green timber borrows the small recordings of dry, at this speed.
    pub green_borrows_at: Positive,
    /// A branch that takes more than this is a large one, J.
    pub branch_j: Positive,
}

/// Work that breaks branches: this share of it goes into one after another.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::sfx) struct SnapsBy {
    pub takes: Share,
    /// What the smallest branch takes and the largest, and how much rarer the large are.
    pub least_j: Positive,
    pub most_j: Positive,
    pub rarer: Positive,
}

/// What a bed follows, W.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::sfx) enum Power {
    /// Pieces dragged along.
    Dragged(Stuff),
    /// The same, by what of a green tree lies on the ground: leaves, or bare wood.
    Leaves,
    Bark,
    /// What is pushed along by the player's own hull: only of that is the steel itself heard.
    AtHull(Stuff),
    /// What lies under the belts.
    Rolled(Stuff),
    /// Small pieces coming down.
    Landed(Stuff),
    /// A crown going through the air.
    Air,
    /// The earth that a shell's burst threw up, coming down.
    Earth,
}

/// A kind of recording that goes round.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::sfx) enum Tape {
    MasonryDragged,
    TimberDragged,
    RubbleLight,
    RubbleHeavy,
    Crumble,
    Twigs,
    Bark,
    Crackle,
    Crown,
    Foliage,
    HullOnMasonry,
    HullOnTimber,
    EarthFalls,
}

impl Tape {
    pub(super) fn takes(self, clips: &Clips) -> &Takes {
        match self {
            Self::MasonryDragged => &clips.masonry_dragged,
            Self::TimberDragged => &clips.timber_dragged,
            Self::RubbleLight => &clips.rubble_light,
            Self::RubbleHeavy => &clips.rubble_heavy,
            Self::Crumble => &clips.crumble,
            Self::Twigs => &clips.twigs,
            Self::Bark => &clips.bark,
            Self::Crackle => &clips.crackle,
            Self::Crown => &clips.crown,
            Self::Foliage => &clips.foliage,
            Self::HullOnMasonry => &clips.hull_on_masonry,
            Self::HullOnTimber => &clips.hull_on_timber,
            Self::EarthFalls => &clips.earth_falls,
        }
    }
}

/// A loop that sounds for as long as something goes on: as loud as the root of its power.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::sfx) struct Bed {
    /// And which take of it, from 1.
    pub tape: (Tape, usize),
    /// The sum of these.
    pub follows: Vec<Power>,
    /// At this power it has the level of its seat.
    whole_w: Positive,
    /// Under it, it falls as the root of the power to this power; over it, it rises as its
    /// logarithm, to no more than `most`.
    grows: Positive,
    most: Positive,
    pub seats: BySeat,
    speed: Dragging,
    /// How fast it follows its power up, and down.
    pub follows_s: (Positive, Positive),
}

/// How fast a bed plays: at rest, how much faster for every m/s of what is dragged, and at most.
#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "(Positive, Amount, Positive)")]
struct Dragging {
    rests: f32,
    gains: f32,
    most: f32,
}

impl TryFrom<(Positive, Amount, Positive)> for Dragging {
    type Error = String;

    fn try_from((rests, gains, most): (Positive, Amount, Positive)) -> Result<Self, String> {
        let (rests, gains, most) = (rests.0, gains.0, most.0);
        if rests > most || most > FASTEST as f32 {
            return Err(format!(
                "a loop plays at {rests} at rest and at most at {most}: that must be no less, and at \
                 most {FASTEST}"
            ));
        }
        Ok(Self { rests, gains, most })
    }
}

impl BreakingMix {
    pub(in crate::sfx) fn size(&self, joules: f32) -> f32 {
        (joules / self.joules.0.0).cbrt()
    }
}

/// `share` of the way from the one to the other.
pub(super) fn between((from, to): (Positive, Positive), share: f32) -> f32 {
    from.0.lerp(to.0, share)
}

impl Crash {
    pub(super) fn heard(&self, joules: f32) -> bool {
        joules >= self.from_j.0
    }

    /// What a size adds to its level, dB.
    pub(super) fn grown_db(&self, size: f32) -> f32 {
        20.0 * self.grows.0 * size.log10()
    }

    /// How fast it plays.
    pub(super) fn paced(&self, size: f32) -> f32 {
        self.speed.0 * size.powf(-self.deepens.0)
    }
}

impl Bed {
    /// Its amplitude under `watts`, against that at `whole_w`.
    pub(super) fn loud(&self, watts: f32) -> f32 {
        let share = (watts / self.whole_w.0).sqrt().powf(self.grows.0);
        let share = if share > 1.0 { 1.0 + share.ln() } else { share };
        share.min(self.most.0)
    }

    pub(super) fn paced(&self, mps: f32) -> f32 {
        (self.speed.rests + self.speed.gains * mps).min(self.speed.most)
    }
}

/// What a piece struck.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum On {
    /// A tank's, the player's own or another.
    Hull {
        own: bool,
    },
    Earth,
    /// Other pieces, a house, a rock, crushed rubble.
    Hard,
}

/// Something that is heard once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum What {
    /// Matter that came apart.
    Opened(Stuff),
    /// Matter that cracked, and holds.
    Creaked(Stuff),
    /// Matter a round went into.
    Pierced(Stuff),
    /// A piece that was struck, or landed; `leafy` with some of a crown on it.
    Struck { stuff: Stuff, on: On, leafy: bool },
    /// A branch.
    Snapped,
}

impl What {
    /// The two make one sound, if they are near. What a piece lies on, and whether a crown is on it, are
    /// told by the louder.
    fn joins(self, other: Self) -> bool {
        self.kind() == other.kind()
    }

    fn kind(self) -> Self {
        match self {
            Self::Struck { stuff, on, .. } => Self::Struck {
                stuff,
                on: if on == On::Earth { On::Hard } else { on },
                leafy: false,
            },
            other => other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Happened {
    pub what: What,
    /// The root of the construction it happened to.
    pub to: Entity,
    pub at: Vec3,
    pub joules: f32,
}

/// Contacts that are one sound: placed at the largest, with the energy of all.
struct Group {
    sum: Happened,
    largest_j: f32,
}

/// What is still to be sounded, and what was.
#[derive(Default)]
pub(super) struct Gathering {
    /// Of the step before: contacts of the next may still join them.
    open: Vec<Group>,
    /// The last blow of a kind on a construction, and the step it was in.
    blows: HashMap<(What, Entity), (f32, u32)>,
}

impl Gathering {
    /// Takes in what happened in a step, and gives what nothing can join any more.
    pub(super) fn take(&mut self, mut happened: Vec<Happened>) -> Vec<Happened> {
        happened.sort_unstable_by(|one, other| other.joules.total_cmp(&one.joules));
        let mut fresh: Vec<Group> = Vec::new();
        for one in happened {
            let near = |group: &&mut Group| {
                group.sum.what.joins(one.what) && group.sum.at.distance(one.at) < REACH_M
            };
            let Some(group) = (self.open.iter_mut()).chain(&mut fresh).find(near) else {
                fresh.push(Group {
                    sum: one,
                    largest_j: one.joules,
                });
                continue;
            };
            let joules = group.sum.joules + one.joules;
            if one.joules > group.largest_j {
                (group.sum, group.largest_j) = (one, one.joules);
            }
            group.sum.joules = joules;
        }
        let done = std::mem::replace(&mut self.open, fresh);
        done.into_iter().map(|group| group.sum).collect()
    }

    /// Whether what struck in step `tick` is a blow of its own.
    pub(super) fn is_a_blow(&mut self, struck: &Happened, tick: u32, tick_s: f32) -> bool {
        let What::Struck { on, .. } = struck.what else {
            return true;
        };
        let law = &mix().breaking;
        let (times, fades_s) = match on {
            On::Hull { .. } => law.pushed_anew.0,
            On::Earth | On::Hard => law.lands_anew.0,
        };
        let place = (struck.what.kind(), struck.to);
        let before = self.blows.get(&place).map_or(0.0, |&(joules, then)| {
            joules * (-(tick.wrapping_sub(then) as f32) * tick_s / fades_s.0).exp()
        });
        let blow = struck.joules > times.0 * before;
        if blow {
            self.blows.insert(place, (struck.joules, tick));
        }
        blow
    }
}

/// Work put by until it breaks a branch.
#[derive(Default)]
pub(super) struct Bends {
    has_j: f32,
    /// What the next takes; none before the first.
    next_j: Option<f32>,
}

impl Bends {
    /// The branches that `joules` more break, J each; `draw` is a number from 0 to 1.
    pub(super) fn by(
        &mut self,
        joules: f32,
        law: &SnapsBy,
        mut draw: impl FnMut() -> f32,
    ) -> Vec<f32> {
        let (least, most) = (law.least_j.0, law.most_j.0);
        self.has_j += joules * law.takes.0;
        let mut snapped = Vec::new();
        loop {
            let next = *self.next_j.get_or_insert(least);
            // Resolution: branches at once, in one step; more are not told apart.
            if self.has_j < next || snapped.len() == 4 {
                break;
            }
            self.has_j -= next;
            snapped.push(next);
            self.next_j = Some(least * (most / least).powf(draw().powf(law.rarer.0)));
        }
        self.has_j = self.has_j.min(most);
        snapped
    }
}

/// Something as large as a wall came down.
pub(super) fn is_a_wall(stuff: Stuff, joules: f32, sizes: &Sizes) -> bool {
    stuff == Stuff::Masonry && joules >= sizes.masonry[2].0
}

/// The recordings that `stuff` struck with so much is played with, and how fast.
pub(super) fn struck(stuff: Stuff, joules: f32, sizes: &Sizes) -> (Which, f32) {
    let borrowed = sizes.green_borrows_at.0;
    let under = |least: Positive| joules < least.0;
    match stuff {
        Stuff::Masonry if under(sizes.masonry[0]) => (|clips| &mut clips.brick_small, 1.0),
        Stuff::Masonry if under(sizes.masonry[1]) => (|clips| &mut clips.brick_middle, 1.0),
        Stuff::Masonry => (|clips| &mut clips.brick_large, 1.0),
        Stuff::Timber if under(sizes.timber[0]) => (|clips| &mut clips.timber_small, 1.0),
        Stuff::Timber if under(sizes.timber[1]) => (|clips| &mut clips.timber_middle, 1.0),
        Stuff::Timber => (|clips| &mut clips.timber_large, 1.0),
        Stuff::GreenTimber if under(sizes.green_timber[0]) => {
            (|clips| &mut clips.timber_small, borrowed)
        }
        Stuff::GreenTimber if under(sizes.green_timber[1]) => {
            (|clips| &mut clips.timber_middle, borrowed)
        }
        Stuff::GreenTimber => (|clips| &mut clips.trunk, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HULL: On = On::Hull { own: true };

    fn struck(x: f32, joules: f32) -> Happened {
        struck_on(HULL, x, joules)
    }

    fn struck_on(on: On, x: f32, joules: f32) -> Happened {
        let (stuff, leafy) = (Stuff::Masonry, false);
        Happened {
            what: What::Struck { stuff, on, leafy },
            to: Entity::PLACEHOLDER,
            at: Vec3::X * x,
            joules,
        }
    }

    /// CONTACTS NEAR EACH OTHER ARE ONE SOUND WITH THE ENERGY OF ALL, where the largest is: a wall
    /// pushed over is many contacts in a step, and as many recordings of them would be noise.
    /// Mutants: energies lost, a sound for each, two that are far apart or long after joined, a tree
    /// and the tank that rams it played as two.
    #[test]
    fn near_contacts_are_one_sound() {
        let mut gathering = Gathering::default();
        assert_eq!(
            gathering.take(vec![struck(0.0, 10.0), struck(1.0, 30.0), struck(9.0, 5.0)]),
            []
        );
        // One more in the next step, and one of the step after, which nothing is open for.
        let first = gathering.take(vec![struck(1.5, 2.0)]);
        assert_eq!(first, [struck(1.0, 42.0), struck(9.0, 5.0)]);
        assert_eq!(gathering.take(vec![struck(1.0, 7.0)]), []);
        assert_eq!(gathering.take(Vec::new()), [struck(1.0, 7.0)]);

        let tree = |leafy, joules| Happened {
            what: What::Struck {
                stuff: Stuff::GreenTimber,
                on: HULL,
                leafy,
            },
            ..struck(0.0, joules)
        };
        gathering.take(vec![tree(true, 30.0), tree(false, 10.0)]);
        assert_eq!(gathering.take(Vec::new()), [tree(true, 40.0)]);
    }

    /// WHAT GOES ON IS NOT BLOW UPON BLOW: a wall ground along a hull is struck in every step, and is
    /// heard to grind until something stronger strikes, or it has been still. What comes down is a blow
    /// each time but in the wake of a stronger one. Mutants: a blow each step, a second blow never
    /// heard, the one law read for the other.
    #[test]
    fn what_goes_on_is_no_blow() {
        for (on, even) in [(HULL, false), (On::Hard, true)] {
            let mut gathering = Gathering::default();
            let mut is_a_blow =
                |tick, joules| gathering.is_a_blow(&struck_on(on, 0.0, joules), tick, 1.0 / 32.0);
            assert!(is_a_blow(0, 100.0));
            assert!((1..6).all(|tick| is_a_blow(tick, 100.0) == even), "{on:?}");
            assert!(is_a_blow(6, 1000.0));
            assert!(!is_a_blow(7, 100.0));
            assert!(is_a_blow(200, 100.0));
        }
    }

    /// WORK BREAKS NO MORE BRANCHES THAN IT PAYS FOR, and all it pays for: a tree dragged twice as
    /// hard snaps twice as often. Mutants: a branch each step, work forgotten between them.
    #[test]
    fn work_breaks_the_branches_it_pays_for() {
        for law in &mix().breaking.snaps_by.0 {
            let mut bends = Bends::default();
            let mut draws = (0..).map(|n| (n as f32 * 0.618).fract());
            let work = 0.5 * law.least_j.0 / law.takes.0;
            let steps = 400;
            let snapped: Vec<f32> = (0..steps)
                .flat_map(|_| bends.by(work, law, || draws.next().unwrap()))
                .collect();
            let pays_j = steps as f32 * work * law.takes.0;
            let took_j: f32 = snapped.iter().sum();
            assert!(took_j <= pays_j && took_j > pays_j - 2.0 * law.most_j.0);
            assert!((snapped.iter()).all(|j| (law.least_j.0..=law.most_j.0).contains(j)));
        }
    }
}
