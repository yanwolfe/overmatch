//! How shells and belts get to a gun: the rule of `.agents/docs/design/loading.md` as pure state.
//!
//! [`ShellSupply`] is a gun loaded shell by shell, [`BeltGate`] one fed by a belt, [`WeaponGate`]
//! all of a tank's guns and the spare belts they share. The server steps it
//! ([`WeaponGate::worked`], from `crate::shooting`) and sends it to the tank's own player alone. A
//! client steps nothing: it reads it at its own clock ([`ShellSupply::view`]).
//!
//! Every step gives the state that follows, or `None` when nothing changes, so an unchanged state
//! is never sent again. A job is stored as what was left of it at one tick and the rate it goes on
//! at: its progress is worked out from the clock.

use std::borrow::Cow;
use std::ops::Range;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::model::Weapon;
use crate::damage::{CrewAtWork, Part, Requirement};
use crate::provenance::Sourced;
use crate::sim_tick::{SimMoment, SimTick, TickSpan};
use crate::spec::FireCycle;

/// The laws every tank shares, from `assets/shooting.ron`.
#[derive(Deserialize)]
#[serde(try_from = "LoadingLawFile")]
pub(crate) struct LoadingLaw {
    /// Taking a shell back out goes this many times as fast as it went in.
    undo_speed: f32,
    /// How long a loader stands idle before starting on the ready shells.
    rest: TickSpan,
    /// How long a machine gun has been silent before its half-used belt is changed.
    quiet: TickSpan,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadingLawFile {
    undo_speed: Sourced<f32>,
    rest_secs: Sourced<f64>,
    quiet_secs: Sourced<f64>,
}

impl TryFrom<LoadingLawFile> for LoadingLaw {
    type Error = String;
    fn try_from(file: LoadingLawFile) -> Result<Self, String> {
        let undo_speed = file.undo_speed.0;
        if !undo_speed.is_finite() || undo_speed < 1.0 {
            return Err(format!(
                "loading.undo_speed must be finite and >= 1 (got {undo_speed}): undoing a load \
                 never takes longer than making it"
            ));
        }
        let span = |field: &str, secs: Sourced<f64>| {
            TickSpan::from_secs(secs.0).map_err(|err| format!("loading.{field}: {err}"))
        };
        Ok(Self {
            undo_speed,
            rest: span("rest_secs", file.rest_secs)?,
            quiet: span("quiet_secs", file.quiet_secs)?,
        })
    }
}

impl LoadingLaw {
    /// How long taking a shell out takes when it takes `load` to put in.
    fn undone(&self, load: TickSpan) -> TickSpan {
        TickSpan::of((f64::from(load.raw()) / f64::from(self.undo_speed)).ceil() as u32)
    }
}

fn law() -> &'static LoadingLaw {
    &crate::shooting::law().loading
}

/// A crew's rate of work, in (0, 1]: finite, so equality is reflexive.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(try_from = "f32")]
pub struct LoadRate(f32);

impl Eq for LoadRate {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InvalidLoadRate(f32);

impl std::fmt::Display for InvalidLoadRate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "load rate {} must be finite and in (0, 1]", self.0)
    }
}

impl TryFrom<f32> for LoadRate {
    type Error = InvalidLoadRate;
    fn try_from(rate: f32) -> Result<Self, Self::Error> {
        if rate > 0.0 && rate <= 1.0 {
            Ok(Self(rate))
        } else {
            Err(InvalidLoadRate(rate))
        }
    }
}

impl LoadRate {
    /// IEEE binary32 exactly: value = mantissa / 2^shift. A rate is positive and at most one, so
    /// normal and subnormal forms both have a positive shift.
    fn ratio(self) -> (u32, u32) {
        let bits = self.0.to_bits();
        let exponent = (bits >> 23) & 0xff;
        let fraction = bits & 0x7f_ffff;
        if exponent == 0 {
            (fraction, 149)
        } else {
            (fraction | (1 << 23), 150 - exponent)
        }
    }
}

/// A share of one whole job, in units of 2^-63 of it.
/// Resolution: work done is rounded up to a whole unit, so a load turned round or paused at any
/// tick ends on the tick it would have, and the product with a binary32 rate fits `u128`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "u64")]
pub struct LoadShare(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidLoadShare(u64);

impl std::fmt::Display for InvalidLoadShare {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "work units {} exceed one whole job ({})",
            self.0,
            1_u64 << 63
        )
    }
}

impl TryFrom<u64> for LoadShare {
    type Error = InvalidLoadShare;
    fn try_from(units: u64) -> Result<Self, Self::Error> {
        if units <= Self::WHOLE.0 {
            Ok(Self(units))
        } else {
            Err(InvalidLoadShare(units))
        }
    }
}

impl LoadShare {
    const WHOLE: Self = Self(1 << 63);

    /// The rest of the job.
    fn other(self) -> Self {
        Self(Self::WHOLE.0 - self.0)
    }

    fn fraction(self) -> f32 {
        (self.0 as f64 / Self::WHOLE.0 as f64) as f32
    }
}

/// One job of the crew's, and how much of it is left. The span it takes at the full rate is not
/// here: whoever holds the job names it from the tank's data, the same on both ends of the wire.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum CrewWork {
    /// `left` of it remained at `since`, and it goes on at `rate`.
    Running {
        left: LoadShare,
        since: SimTick,
        rate: LoadRate,
    },
    /// Nobody can do it: it waits where it is.
    Waiting { left: LoadShare },
}

impl CrewWork {
    pub(crate) fn begun(now: SimTick, rate: f32) -> Self {
        Self::with(LoadShare::WHOLE, now, rate)
    }

    fn with(left: LoadShare, now: SimTick, rate: f32) -> Self {
        if rate == 0.0 {
            return Self::Waiting { left };
        }
        Self::Running {
            left,
            since: now,
            rate: LoadRate::try_from(rate).expect("a requirement serves a rate in [0, 1]"),
        }
    }

    /// What is left of a job that takes `span` at the full rate.
    fn left(self, now: SimTick, span: TickSpan) -> LoadShare {
        let (left, since, rate) = match self {
            Self::Waiting { left } => return left,
            Self::Running { left, since, rate } => (left, since, rate),
        };
        // A client's clock can stand before the tick the server started at: nothing is done yet.
        let elapsed = (now.raw().wrapping_sub(since.raw()) as i32).max(0) as u32;
        let (mantissa, shift) = rate.ratio();
        let product = u128::from(elapsed) * u128::from(mantissa);
        let (numerator, denominator) = if shift <= 63 {
            (product << (63 - shift), u128::from(span.raw()))
        } else {
            (product, u128::from(span.raw()) << (shift - 63))
        };
        let done = numerator.div_ceil(denominator);
        LoadShare(u128::from(left.0).saturating_sub(done) as u64)
    }

    /// The job from `now` on at `rate`; a rate that has not changed leaves the value as it is.
    fn served(self, now: SimTick, span: TickSpan, rate: f32) -> Self {
        match self {
            Self::Running { rate: held, .. } if held.0 == rate => self,
            Self::Waiting { .. } if rate == 0.0 => self,
            _ => Self::with(self.left(now, span), now, rate),
        }
    }

    /// The same job turned round: what was done is what is left to undo.
    fn turned(self, now: SimTick, span: TickSpan) -> Self {
        let left = self.left(now, span).other();
        match self {
            Self::Running { rate, .. } => Self::Running {
                left,
                since: now,
                rate,
            },
            Self::Waiting { .. } => Self::Waiting { left },
        }
    }

    fn due(self, now: SimTick, span: TickSpan) -> bool {
        matches!(self, Self::Running { .. }) && self.left(now, span).0 == 0
    }

    /// Seconds to go; `None` while nobody can do it.
    fn secs(self, now: SimTick, span: TickSpan) -> Option<f32> {
        match self {
            Self::Running { rate, .. } => {
                Some(self.left(now, span).fraction() * span.secs() / rate.0)
            }
            Self::Waiting { .. } => None,
        }
    }
}

/// A tank's places for one gun's shells, in groups that share a load time, and who refills the
/// first. There is at least one group, each is slower to load from than the one before it, and
/// there is a refill exactly when there is something to refill from.
#[derive(Clone, Debug, PartialEq)]
pub struct Racks {
    groups: Vec<PlaceGroup>,
    refill: Option<Refill>,
}

/// The places are numbered through the groups, the first group's first, and each group's in the
/// order they fill: they empty from the end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaceGroup {
    pub places: u16,
    /// From here into the gun, at least one tick.
    pub load: TickSpan,
}

/// Moving a shell from further back into the first group.
#[derive(Clone, Debug, PartialEq)]
pub struct Refill {
    /// For one shell, at least one tick.
    pub span: TickSpan,
    pub by: Requirement,
}

impl Racks {
    /// The error names the field of the sheet's `Single` to fix.
    pub(crate) fn new(groups: Vec<PlaceGroup>, refill: Option<Refill>) -> Result<Self, String> {
        if groups.is_empty() || groups.len() > usize::from(u8::MAX) {
            return Err(format!(
                "Single.places: {} groups — author at least one group of places and at most {}",
                groups.len(),
                u8::MAX
            ));
        }
        if let Some(index) = groups.iter().position(|group| group.places == 0) {
            return Err(format!(
                "Single.places[{index}].racks have no place — a group has one, or leave it out"
            ));
        }
        if let Some(index) = groups
            .windows(2)
            .position(|pair| pair[1].load.raw() <= pair[0].load.raw())
        {
            return Err(format!(
                "Single.places[{}].load_secs is no longer than the group's before it — the groups \
                 are listed from the fastest to load from, and equal ones are one group",
                index + 1
            ));
        }
        if refill.is_some() != (groups.len() > 1) {
            return Err(format!(
                "Single.refill: {} beside {} — the first group is refilled exactly when there is \
                 a further one",
                if refill.is_some() { "one" } else { "none" },
                if groups.len() > 1 {
                    "several groups of places"
                } else {
                    "one group of places"
                },
            ));
        }
        Ok(Self { groups, refill })
    }

    /// One group with room for any load a test stows, `load` to load from: a gun with no further
    /// places.
    #[cfg(test)]
    pub(crate) fn one_group(load: TickSpan) -> Self {
        let places = 1000;
        Self::new(vec![PlaceGroup { places, load }], None).expect("one group of places")
    }

    /// The fastest to load from first: the ready one.
    pub fn groups(&self) -> &[PlaceGroup] {
        &self.groups
    }

    pub fn refill(&self) -> Option<&Refill> {
        self.refill.as_ref()
    }

    fn places(&self) -> usize {
        (self.groups.iter())
            .map(|group| usize::from(group.places))
            .sum()
    }

    /// The places of `group`, by number.
    fn of_group(&self, group: usize) -> Range<usize> {
        let first = (self.groups[..group].iter())
            .map(|group| usize::from(group.places))
            .sum();
        first..first + usize::from(self.groups[group].places)
    }

    fn load(&self, group: u8) -> TickSpan {
        self.groups
            .get(usize::from(group))
            .expect("a supply's groups are its sheet's: built from it, or admitted against it")
            .load
    }

    fn span(&self, group: u8, way: Way) -> TickSpan {
        match way {
            Way::In => self.load(group),
            Way::Out => law().undone(self.load(group)),
        }
    }
}

/// A shell out of its place: its kind, by index into [`Weapon::rounds`], and the group it is from.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Shell {
    pub kind: u8,
    pub from: u8,
}

/// Which way a shell in hand is going.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Way {
    /// Into the gun.
    In,
    /// Back to its place.
    Out,
}

/// The gun and the loader's hands.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Breech {
    Loaded {
        shell: Shell,
        loader: Loader,
    },
    /// A shell in hand. `was_in` when it is on its way out of the gun.
    Loading {
        shell: Shell,
        was_in: bool,
        way: Way,
        work: CrewWork,
    },
    /// Nothing in the gun, and nothing left to load.
    Empty,
}

/// What the loader does while the gun is loaded.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Loader {
    Resting {
        since: SimTick,
    },
    /// Carrying a shell forward to the first group. It counts where it came from until it lies
    /// there.
    Refilling {
        work: CrewWork,
    },
    /// At another job, a machine gun's belt.
    Away,
}

/// Which places hold a shell: a bit for each, the first place's the lowest of the first byte.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
struct Lying(Vec<u8>);

impl Lying {
    fn none(places: usize) -> Self {
        Self(vec![0; places.div_ceil(8)])
    }

    fn holds(&self, place: usize) -> bool {
        (self.0[place / 8] >> (place % 8)) & 1 == 1
    }

    fn set(&mut self, place: usize, lies: bool) {
        let bit = 1 << (place % 8);
        if lies {
            self.0[place / 8] |= bit;
        } else {
            self.0[place / 8] &= !bit;
        }
    }

    fn count(&self) -> u32 {
        self.0.iter().map(|byte| byte.count_ones()).sum()
    }

    /// It has a bit for each of `places`, and none set beyond them.
    fn is_of(&self, places: usize) -> bool {
        self.0.len() == places.div_ceil(8)
            && (places..8 * self.0.len()).all(|beyond| !self.holds(beyond))
    }
}

/// One gun's shells: the one in the gun, the ones in their places, and the loader's work.
///
/// Invariant ([`Self::admit`]): the shells in the places, in hand and in the gun are together the
/// shells left of every kind. Which kind lies in which place is not known.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ShellSupply {
    lying: Lying,
    /// Shells left of each kind, the one in the gun or in hand among them.
    left: Vec<u16>,
    /// The kind the next load takes. There is a shell of it while there is a shell of any.
    next: u8,
    breech: Breech,
}

/// Why a gate a peer sent is not one of the tank's weapons can be in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ForeignGate {
    Weapons {
        sent: usize,
        held: usize,
    },
    /// Shells for a belt, or a belt for shells.
    Feed,
    /// Shells in other places than the tank's own.
    Places {
        held: usize,
    },
    Kinds {
        sent: usize,
        held: usize,
    },
    /// A shell from a group the tank has not.
    NoSuchGroup(u8),
    /// A shell in the gun, in hand or next of a kind that is not there.
    NoneOfKind(u8),
    /// The shells in their places and out of them are not the shells left.
    Uncounted {
        lying: u32,
        out: u32,
        left: u32,
    },
    /// More rounds on a belt than it holds.
    Belt {
        rounds: u32,
        holds: u32,
    },
    /// More spare rounds than the tank set out with.
    Spare {
        rounds: u32,
        carried: u32,
    },
    /// A round on a mode its fuze does not list.
    NoSuchMode,
}

impl std::fmt::Display for ForeignGate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Weapons { sent, held } => {
                write!(f, "with {sent} weapons, but this tank has {held}")
            }
            Self::Feed => write!(f, "with a belt in a gun that takes shells, or the reverse"),
            Self::Places { held } => {
                write!(f, "with shells in other places than this tank's {held}")
            }
            Self::Kinds { sent, held } => {
                write!(f, "with {sent} kinds of shell, but its gun takes {held}")
            }
            Self::NoSuchGroup(group) => write!(
                f,
                "with a shell from rack {}, which this tank does not have",
                group + 1
            ),
            Self::NoneOfKind(kind) => write!(
                f,
                "with a shell of kind {} in use, but none of that kind left",
                kind + 1
            ),
            Self::Uncounted { lying, out, left } => write!(
                f,
                "with {lying} shells in the racks and {out} in use, but {left} left in all"
            ),
            Self::Belt { rounds, holds } => {
                write!(f, "with {rounds} rounds on a belt that holds {holds}")
            }
            Self::Spare { rounds, carried } => {
                write!(
                    f,
                    "with {rounds} spare rounds, but it set out with {carried}"
                )
            }
            Self::NoSuchMode => write!(f, "with a fuze set to a mode it does not have"),
        }
    }
}

impl ShellSupply {
    /// A tank as it goes into battle with `load` shells of each kind: one of the first kind in the
    /// gun, the others in the first places. The sheet's gate holds the load to the places.
    pub fn stowed(racks: &Racks, load: &[u16]) -> Self {
        let mut supply = Self {
            lying: Lying::none(racks.places()),
            left: load.to_vec(),
            next: 0,
            breech: Breech::Empty,
        };
        supply.pass_over_what_ran_out();
        let shells = load.iter().map(|&count| usize::from(count)).sum::<usize>();
        let Some(rest) = shells.checked_sub(1) else {
            return supply;
        };
        supply.breech = Breech::Loaded {
            shell: Shell {
                kind: supply.next,
                from: 0,
            },
            loader: Loader::Resting {
                since: SimTick::new(0),
            },
        };
        assert!(
            rest <= racks.places(),
            "the sheet's gate refuses more shells than places"
        );
        for place in 0..rest {
            supply.lying.set(place, true);
        }
        supply
    }

    /// `self`, which a peer sent, is one a gun with these places and `kinds` of shell can be in.
    fn admit(&self, racks: &Racks, kinds: usize) -> Result<(), ForeignGate> {
        let held = racks.places();
        if !self.lying.is_of(held) {
            return Err(ForeignGate::Places { held });
        }
        if self.left.len() != kinds {
            return Err(ForeignGate::Kinds {
                sent: self.left.len(),
                held: kinds,
            });
        }
        let shell = self.out();
        let left = self.left.iter().map(|&count| u32::from(count)).sum::<u32>();
        let lying = self.lying.count();
        let out = u32::from(shell.is_some());
        // An empty gun has nothing left to load.
        if lying + out != left || (out == 0 && left > 0) {
            return Err(ForeignGate::Uncounted { lying, out, left });
        }
        if let Some(Shell { from, .. }) = shell
            && usize::from(from) >= racks.groups.len()
        {
            return Err(ForeignGate::NoSuchGroup(from));
        }
        let none = |kind: u8| self.left.get(usize::from(kind)).is_none_or(|&n| n == 0);
        let named = shell.map(|shell| shell.kind).into_iter();
        match named
            .chain((left > 0).then_some(self.next))
            .find(|&kind| none(kind))
        {
            Some(kind) => Err(ForeignGate::NoneOfKind(kind)),
            None if usize::from(self.next) >= kinds => Err(ForeignGate::NoneOfKind(self.next)),
            None => Ok(()),
        }
    }

    /// The kind of the shell in the gun.
    pub fn chambered(&self) -> Option<u8> {
        match self.breech {
            Breech::Loaded { shell, .. } => Some(shell.kind),
            Breech::Loading { .. } | Breech::Empty => None,
        }
    }

    pub fn next(&self) -> u8 {
        self.next
    }

    pub fn left(&self) -> &[u16] {
        &self.left
    }

    /// The shell in the gun or in hand.
    fn out(&self) -> Option<Shell> {
        match self.breech {
            Breech::Loaded { shell, .. } | Breech::Loading { shell, .. } => Some(shell),
            Breech::Empty => None,
        }
    }

    /// Whether a shell lies in `place` ([`PlaceGroup`]). One being carried forward lies where it
    /// came from.
    pub(crate) fn lies_in(&self, place: usize) -> bool {
        self.lying.holds(place)
    }

    fn lying_in(&self, racks: &Racks, group: usize) -> impl DoubleEndedIterator<Item = usize> {
        (racks.of_group(group)).filter(|&place| self.lying.holds(place))
    }

    fn free(&self, mut places: Range<usize>) -> Option<usize> {
        places.find(|&place| !self.lying.holds(place))
    }

    /// Whether a shell is being carried forward.
    pub fn refilling(&self) -> bool {
        matches!(
            self.breech,
            Breech::Loaded {
                loader: Loader::Refilling { .. },
                ..
            }
        )
    }

    /// The place the next refill takes a shell from and the ready one it takes it to.
    fn refillable(&self, racks: &Racks) -> Option<(usize, usize)> {
        let to = self.free(racks.of_group(0))?;
        let from =
            (1..racks.groups.len()).find_map(|group| self.lying_in(racks, group).next_back())?;
        Some((from, to))
    }

    fn with(&self, breech: Breech) -> Self {
        Self {
            breech,
            ..self.clone()
        }
    }

    /// One tick of the shell in hand, by whoever `load` names.
    fn loaded(
        &self,
        racks: &Racks,
        load: &Requirement,
        now: SimTick,
        crew: &mut CrewAtWork<impl Fn(Part) -> f32>,
    ) -> Option<Self> {
        let Breech::Loading {
            shell,
            was_in,
            way,
            work,
        } = self.breech
        else {
            return None;
        };
        let rate = (crew.serve(load)).expect("the one gun with shells is served before anything");
        if way == Way::Out && shell.kind == self.next {
            // The kind picked in its place was lost, and this one is the next left.
            let mut next = self.clone();
            next.send(racks, now, Way::In);
            return Some(next);
        }
        let span = racks.span(shell.from, way);
        let served = work.served(now, span, rate);
        if !served.due(now, span) {
            return (served != work).then(|| {
                self.with(Breech::Loading {
                    shell,
                    was_in,
                    way,
                    work: served,
                })
            });
        }
        Some(match way {
            Way::In => self.with(Breech::Loaded {
                shell,
                loader: Loader::Resting { since: now },
            }),
            Way::Out => {
                let mut next = self.clone();
                next.put_back(racks, shell.from);
                next.load_next(racks, now, rate);
                next
            }
        })
    }

    /// One tick of what the loader does while the gun is loaded and the first group has room. A
    /// refill ends when the last shell further back is lost.
    fn refilled(
        &self,
        racks: &Racks,
        now: SimTick,
        crew: &mut CrewAtWork<impl Fn(Part) -> f32>,
    ) -> Option<Self> {
        let Breech::Loaded { shell, loader } = self.breech else {
            return None;
        };
        let resting = Loader::Resting { since: now };
        let Some((from, to)) = self.refillable(racks) else {
            let shell = self.refilling().then_some(shell)?;
            return Some(self.with(Breech::Loaded {
                shell,
                loader: resting,
            }));
        };
        let Refill { span, by } = racks
            .refill()
            .expect("racks of several groups have a refill");
        let mut next = Cow::Borrowed(self);
        let doing = match (crew.serve(by), loader) {
            // The shell this tick was spent on is in the gun, and the rest begins.
            (None, Loader::Resting { since }) if since == now => loader,
            (None, _) => Loader::Away,
            (Some(_), Loader::Away) => resting,
            (Some(rate), Loader::Resting { since })
                if rate > 0.0 && now.has_reached(since.after(law().rest)) =>
            {
                Loader::Refilling {
                    work: CrewWork::begun(now, rate),
                }
            }
            (Some(_), Loader::Resting { .. }) => loader,
            (Some(rate), Loader::Refilling { work }) => {
                let work = work.served(now, *span, rate);
                if work.due(now, *span) {
                    let next = next.to_mut();
                    next.lying.set(from, false);
                    next.lying.set(to, true);
                    match next.refillable(racks) {
                        Some(_) => Loader::Refilling {
                            work: CrewWork::begun(now, rate),
                        },
                        None => resting,
                    }
                } else {
                    Loader::Refilling { work }
                }
            }
        };
        (doing != loader).then(|| {
            let mut next = next.into_owned();
            next.breech = Breech::Loaded {
                shell,
                loader: doing,
            };
            next
        })
    }

    /// The shell in the gun is fired, and the next load begins at `rate`. A refill breaks off.
    fn fired(&self, racks: &Racks, now: SimTick, rate: f32) -> Self {
        let kind = self
            .chambered()
            .expect("a gun fires the shell in it, read in the same tick");
        let mut next = self.clone();
        next.left[usize::from(kind)] -= 1;
        next.pass_over_what_ran_out();
        next.load_next(racks, now, rate);
        next
    }

    /// The shell in `place` is gone; `None` when none lies there. Its kind is drawn from those
    /// lying in the tank: `draw(n)` is a number below `n`, each as likely.
    pub(crate) fn lost(&self, place: usize, draw: impl FnOnce(usize) -> usize) -> Option<Self> {
        if !self.lying.holds(place) {
            return None;
        }
        let mut stowed = self.left.clone();
        if let Some(shell) = self.out() {
            stowed[usize::from(shell.kind)] -= 1;
        }
        let kinds = (stowed.iter().enumerate())
            .flat_map(|(kind, &count)| std::iter::repeat_n(kind, usize::from(count)));
        let kind = (kinds.clone().nth(draw(kinds.count())))
            .expect("a shell lying in a place is one of those left");
        let mut next = self.clone();
        next.lying.set(place, false);
        next.left[kind] -= 1;
        next.pass_over_what_ran_out();
        Some(next)
    }

    /// The player picks `kind`, one of the tank's. A kind that has run out changes nothing.
    ///
    /// While a shell is on its way, picking another kind takes it back out from where it is, and
    /// picking its own kind again turns it round. With a shell in the gun the first pick only
    /// marks the next load; the second takes the shell out, and while nobody can, the gun keeps it.
    /// A shell goes back where it came from, so changing one's mind is never faster than waiting.
    fn picked(&self, racks: &Racks, now: SimTick, kind: u8, rate: f32) -> Option<Self> {
        if self.left[usize::from(kind)] == 0 {
            return None;
        }
        let mut next = self.clone();
        next.next = kind;
        match self.breech {
            Breech::Loading { shell, .. } => {
                let wanted = if kind == shell.kind {
                    Way::In
                } else {
                    Way::Out
                };
                next.send(racks, now, wanted);
            }
            Breech::Loaded { shell, .. }
                if kind == self.next && kind != shell.kind && rate > 0.0 =>
            {
                next.breech = Breech::Loading {
                    shell,
                    was_in: true,
                    way: Way::Out,
                    work: CrewWork::begun(now, rate),
                };
            }
            Breech::Loaded { .. } | Breech::Empty => {}
        }
        (next != *self).then_some(next)
    }

    /// The shell in hand goes `wanted` from where it is.
    fn send(&mut self, racks: &Racks, now: SimTick, wanted: Way) {
        if let Breech::Loading {
            shell, way, work, ..
        } = &mut self.breech
            && *way != wanted
        {
            *work = work.turned(now, racks.span(shell.from, *way));
            *way = wanted;
        }
    }

    /// Whether a hit took shells out of the racks since `before`, this gun a moment ago: fewer are
    /// left, beyond the one it fired.
    pub(crate) fn lost_since(&self, before: &Self) -> bool {
        let left = |supply: &Self| supply.left.iter().map(|&n| u32::from(n)).sum::<u32>();
        let fired = before.chambered().is_some()
            && match self.breech {
                Breech::Loaded { .. } => false,
                Breech::Loading { was_in, .. } => !was_in,
                Breech::Empty => true,
            };
        left(self) + u32::from(fired) < left(before)
    }

    /// A shell goes back to the group it came from, or the next one further back with room.
    fn put_back(&mut self, racks: &Racks, from: u8) {
        let first = racks.of_group(usize::from(from)).start;
        let place = (self.free(first..racks.places())).expect(
            "a tank holds no more shells than places, and only the first group is refilled",
        );
        self.lying.set(place, true);
    }

    /// The fastest group with a shell in it, and its place: where the next load comes from.
    fn nearest(&self, racks: &Racks) -> Option<(usize, usize)> {
        (0..racks.groups.len())
            .find_map(|group| Some((group, self.lying_in(racks, group).next_back()?)))
    }

    /// Takes a shell of the next kind.
    fn load_next(&mut self, racks: &Racks, now: SimTick, rate: f32) {
        self.breech = match self.nearest(racks) {
            Some((group, place)) => {
                self.lying.set(place, false);
                Breech::Loading {
                    shell: Shell {
                        kind: self.next,
                        from: u8::try_from(group).expect("the sheet's gate bounds the groups"),
                    },
                    was_in: false,
                    way: Way::In,
                    work: CrewWork::begun(now, rate),
                }
            }
            None => Breech::Empty,
        };
    }

    /// The next kind stays, unless it has run out and another has not.
    fn pass_over_what_ran_out(&mut self) {
        if self.left[usize::from(self.next)] == 0
            && let Some(kind) = self.left.iter().position(|&count| count > 0)
        {
            self.next = u8::try_from(kind).expect("the sheet's gate bounds the kinds");
        }
    }

    /// The gun's loading at `now`, for whoever shows or sounds it; `load` is the rate a load begun
    /// now would be served at.
    pub fn view(&self, racks: &Racks, now: SimTick, load: f32) -> LoadView {
        let load_from = |group: usize| (load > 0.0).then(|| racks.groups[group].load.secs() / load);
        let gun = match self.breech {
            Breech::Empty => GunView::Empty,
            Breech::Loaded { shell, .. } => GunView::Loaded {
                shell,
                next: self.nearest(racks).and_then(|(group, _)| {
                    let fetched = group > 0;
                    load_from(group).map(|secs| NextLoad { secs, fetched })
                }),
            },
            Breech::Loading {
                shell,
                was_in,
                way,
                work,
            } => {
                let span = racks.span(shell.from, way);
                let whole = racks.load(shell.from).secs();
                let left = work.left(now, span).fraction();
                let to_go = work.secs(now, span);
                GunView::Loading {
                    shell,
                    was_in,
                    way,
                    whole,
                    along: whole
                        * match way {
                            Way::In => 1.0 - left,
                            Way::Out => left,
                        },
                    fetching: whole - racks.groups[0].load.secs(),
                    secs: match way {
                        Way::In => to_go,
                        // The next load can take a place this shell goes back to.
                        Way::Out => {
                            let back = usize::from(shell.from);
                            let group = (self.nearest(racks)).map_or(back, |(at, _)| at.min(back));
                            to_go.zip(load_from(group)).map(|(out, load)| out + load)
                        }
                    },
                }
            }
        };
        let refill = match (self.breech, &racks.refill) {
            (
                Breech::Loaded {
                    loader: Loader::Refilling { work },
                    ..
                },
                Some(Refill { span, .. }),
            ) => Some(Refilling {
                progress: 1.0 - work.left(now, *span).fraction(),
                secs: work.secs(now, *span),
            }),
            _ => None,
        };
        LoadView { gun, refill }
    }

    /// The ready shells to show: a shell on its way into the gun keeps its place until it is in,
    /// and one on its way out shows again when it is back.
    pub fn ready(&self, racks: &Racks) -> u16 {
        let in_hand = matches!(
            self.breech,
            Breech::Loading {
                shell: Shell { from: 0, .. },
                was_in: false,
                ..
            }
        );
        self.lying_in(racks, 0).count() as u16 + u16::from(in_hand)
    }
}

/// A gun's loading at one instant ([`ShellSupply::view`]).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LoadView {
    pub gun: GunView,
    /// The shell being carried forward.
    pub refill: Option<Refilling>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Refilling {
    /// 0 at the shell's place, 1 where it lies ready.
    pub progress: f32,
    /// Until then (s); `None` while nobody can carry it.
    pub secs: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GunView {
    /// Nothing in the gun, and nothing left to load.
    Empty,
    /// A shell in the gun; `next` is the next load, if there is one and somebody to do it.
    Loaded {
        shell: Shell,
        next: Option<NextLoad>,
    },
    /// A shell in hand. Its way from its place into the gun is measured in seconds of loading at the
    /// full rate.
    Loading {
        shell: Shell,
        /// Taken out of the gun.
        was_in: bool,
        way: Way,
        whole: f32,
        /// How far from its place it is, whichever way it goes.
        along: f32,
        /// The first part of the way, which a ready shell does not have.
        fetching: f32,
        /// Until a shell is in the gun (s), a load undone first counting both ways; `None` while
        /// nobody can do it.
        secs: Option<f32>,
    },
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct NextLoad {
    pub secs: f32,
    /// From further back than the ready places.
    pub fetched: bool,
}

/// A belt-fed gun: the rounds on it, the moment its mechanism has cycled by, and the change of its
/// belt.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct BeltGate {
    pub rounds: u32,
    pub cycled: SimMoment,
    pub change: Option<CrewWork>,
}

impl BeltGate {
    /// How far the change of the belt, which takes `span`, has come, 0 to 1; `None` while there is
    /// none.
    pub fn changed(&self, span: TickSpan, now: SimTick) -> Option<f32> {
        Some(1.0 - self.change?.left(now, span).fraction())
    }

    /// Whether `spare` rounds hold a belt worth putting on: any for a dry gun, a whole unit in
    /// place of a half-used one.
    fn supplied(&self, unit: u32, spare: u32) -> bool {
        if self.rounds == 0 {
            spare > 0
        } else {
            self.rounds < unit && spare >= unit
        }
    }

    /// One tick of `job` on the belt, whose change `load` asks for and takes `span`: what follows,
    /// with the rounds then left to spare.
    fn worked(
        self,
        job: Job,
        (unit, span): (u32, TickSpan),
        load: &Requirement,
        spare: u32,
        now: SimTick,
        crew: &mut CrewAtWork<impl Fn(Part) -> f32>,
    ) -> Option<(Self, u32)> {
        let supplied = self.supplied(unit, spare);
        let begun = |crew: &mut CrewAtWork<_>| {
            let rate = crew.serve(load).filter(|&rate| rate > 0.0)?;
            let change = Some(CrewWork::begun(now, rate));
            Some((Self { change, ..self }, spare))
        };
        match (job, self.change) {
            (Job::BeltInHand, Some(work)) => {
                let Some(rate) = supplied.then(|| crew.serve(load)).flatten() else {
                    // Called away to the gun's shells, or another gun has had the last unit.
                    let change = None;
                    return Some((Self { change, ..self }, spare));
                };
                let served = work.served(now, span, rate);
                if served.due(now, span) {
                    let on = unit.min(spare);
                    let changed = Self {
                        rounds: on,
                        change: None,
                        ..self
                    };
                    return Some((changed, spare - on + self.rounds));
                }
                let change = Some(served);
                (served != work).then_some((Self { change, ..self }, spare))
            }
            (Job::DryBelt, None) if supplied && self.rounds == 0 => begun(crew),
            (Job::HalfUsedBelt, None)
                if supplied
                    && self.rounds > 0
                    && now.has_reached(self.cycled.tick.after(law().quiet)) =>
            {
                begun(crew)
            }
            _ => None,
        }
    }
}

/// What the crew does on a tank's guns, in the order it is done: whoever serves one job is not there
/// for the next ([`CrewAtWork`]).
#[derive(Clone, Copy)]
enum Job {
    /// The shell on its way into the gun or out of it.
    Shell,
    /// The changes of belts already begun.
    BeltInHand,
    /// A new belt for a gun that has none.
    DryBelt,
    /// A whole belt for a half-used one, while the gun is quiet.
    HalfUsedBelt,
    /// Shells for the ready places.
    Refill,
}

impl Job {
    const IN_ORDER: [Self; 5] = [
        Self::Shell,
        Self::BeltInHand,
        Self::DryBelt,
        Self::HalfUsedBelt,
        Self::Refill,
    ];
}

/// One weapon's eligibility to fire, and what it fires from.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum WeaponGateState {
    Shells(ShellSupply),
    Belt(BeltGate),
}

/// A weapon's gate is of its fire cycle's kind.
pub(crate) const OF_ITS_CYCLE: &str = "a weapon's gate is built from its own fire cycle at spawn, \
                                       and a client admits a gate against its tank's weapons";

impl WeaponGateState {
    /// The gate a weapon spawns with: loaded, with `load` shells of each kind, or a full belt.
    pub fn stowed(cycle: &FireCycle, load: &[u16]) -> Self {
        match cycle {
            FireCycle::Single(racks) => Self::Shells(ShellSupply::stowed(racks, load)),
            FireCycle::Automatic { unit, .. } => Self::Belt(BeltGate {
                rounds: *unit,
                cycled: SimMoment::start_of(SimTick::new(0)),
                change: None,
            }),
        }
    }

    /// The round the weapon would fire in step `now`, by index into [`Weapon::rounds`], and when it
    /// would leave; `None` while it has none to fire. Belts are of one round.
    pub fn chambered(&self, now: SimTick) -> Option<(u8, SimMoment)> {
        let round = match self {
            Self::Shells(supply) => supply.chambered(),
            Self::Belt(belt) => (belt.rounds > 0 && now.has_reached(belt.cycled.tick)).then_some(0),
        };
        round.map(|round| (round, self.leaves(now)))
    }

    /// When a round fired in step `now` leaves: as the belt's mechanism comes round, if that is in
    /// this step, else as the step starts. A gun that waited for its trigger thus owes nothing for
    /// the wait.
    fn leaves(&self, now: SimTick) -> SimMoment {
        match self {
            Self::Belt(belt) if belt.cycled.tick == now => belt.cycled,
            Self::Belt(_) | Self::Shells(_) => SimMoment::start_of(now),
        }
    }

    /// One tick of `job` on the weapon: what follows, with the belt rounds then left to spare.
    fn worked(
        &self,
        job: Job,
        weapon: &Weapon,
        spare: u32,
        now: SimTick,
        crew: &mut CrewAtWork<impl Fn(Part) -> f32>,
    ) -> Option<(Self, u32)> {
        match (self, &weapon.fire_cycle) {
            (Self::Shells(supply), FireCycle::Single(racks)) => {
                let next = match job {
                    Job::Shell => supply.loaded(racks, &weapon.load, now, crew),
                    Job::Refill => supply.refilled(racks, now, crew),
                    Job::BeltInHand | Job::DryBelt | Job::HalfUsedBelt => None,
                };
                next.map(|supply| (Self::Shells(supply), spare))
            }
            (Self::Belt(belt), FireCycle::Automatic { unit, change, .. }) => belt
                .worked(job, (*unit, *change), &weapon.load, spare, now, crew)
                .map(|(belt, spare)| (Self::Belt(belt), spare)),
            _ => panic!("{OF_ITS_CYCLE}"),
        }
    }

    /// The weapon has fired the round [`Self::chambered`] named: what that leaves, and the load it
    /// starts. A dry belt's change begins with the crew's next tick of work.
    pub fn fired(&self, weapon: &Weapon, now: SimTick, rate: impl Fn(&Requirement) -> f32) -> Self {
        match (self, &weapon.fire_cycle) {
            (Self::Shells(supply), FireCycle::Single(racks)) => {
                Self::Shells(supply.fired(racks, now, rate(&weapon.load)))
            }
            (Self::Belt(belt), FireCycle::Automatic { cyclic, .. }) => {
                let rounds = belt
                    .rounds
                    .checked_sub(1)
                    .expect("a gun fires off a belt with rounds on it, read in the same tick");
                Self::Belt(BeltGate {
                    rounds,
                    cycled: self.leaves(now).after(*cyclic),
                    // A shot breaks off the change of a half-used belt.
                    change: None,
                })
            }
            _ => panic!("{OF_ITS_CYCLE}"),
        }
    }

    /// The player picks round `kind` of the weapon's list; a belt offers no choice.
    pub fn picked(
        &self,
        weapon: &Weapon,
        now: SimTick,
        kind: u8,
        rate: impl Fn(&Requirement) -> f32,
    ) -> Option<Self> {
        match (self, &weapon.fire_cycle) {
            (Self::Shells(supply), FireCycle::Single(racks)) => supply
                .picked(racks, now, kind, rate(&weapon.load))
                .map(Self::Shells),
            (Self::Belt(_), FireCycle::Automatic { .. }) => None,
            _ => panic!("{OF_ITS_CYCLE}"),
        }
    }

    /// The round the player's next load is of, by index into [`Weapon::rounds`].
    pub fn next(&self) -> u8 {
        match self {
            Self::Shells(supply) => supply.next(),
            Self::Belt(_) => 0,
        }
    }
}

#[cfg(test)]
impl WeaponGateState {
    /// A belt with `rounds` on it: ready to fire while there is one.
    pub(crate) fn belt_of(rounds: u32) -> Self {
        Self::Belt(BeltGate {
            rounds,
            cycled: SimMoment::start_of(SimTick::new(0)),
            change: None,
        })
    }
}

/// Every weapon slot's gate, in name-sorted slot order, and the spare belts they share. The server
/// owns it and replicates it to the tank's own player alone.
#[derive(Component, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct WeaponGate {
    pub weapons: Vec<WeaponGateState>,
    /// The rounds beside the guns that the belt-fed ones share, in whole units and the rests of
    /// half-used ones.
    pub spare: u32,
}

impl WeaponGate {
    /// Of one gun with a shell in it and `lying` further ones, in the first places.
    #[cfg(test)]
    pub(crate) fn with_shells(lying: u16) -> Self {
        let racks = Racks::one_group(TickSpan::of(1));
        Self {
            weapons: vec![WeaponGateState::stowed(
                &FireCycle::Single(racks),
                &[lying + 1],
            )],
            spare: 0,
        }
    }

    /// The main gun's shells; `None` for a tank whose guns are all fed from belts.
    pub(crate) fn shells(&self) -> Option<&ShellSupply> {
        self.weapons.iter().find_map(|gun| match gun {
            WeaponGateState::Shells(supply) => Some(supply),
            WeaponGateState::Belt(_) => None,
        })
    }

    /// The main gun's shells left, of every kind; 0 for a tank whose guns are all fed from belts.
    pub(crate) fn shells_left(&self) -> u16 {
        self.shells().map_or(0, |supply| supply.left.iter().sum())
    }

    /// The shell in `place` is gone ([`ShellSupply::lost`]).
    pub(crate) fn lost(&self, place: usize, draw: impl FnOnce(usize) -> usize) -> Option<Self> {
        let mut next = self.clone();
        for gun in &mut next.weapons {
            if let WeaponGateState::Shells(supply) = gun {
                *supply = supply.lost(place, draw)?;
                return Some(next);
            }
        }
        None
    }

    /// One tick of the crew's work on the tank's `weapons`, in slot order.
    pub(crate) fn worked(
        &self,
        weapons: &[&Weapon],
        now: SimTick,
        crew: &mut CrewAtWork<impl Fn(Part) -> f32>,
    ) -> Option<Self> {
        let mut next = Cow::Borrowed(self);
        for job in Job::IN_ORDER {
            for (slot, weapon) in weapons.iter().enumerate() {
                let state = &next.weapons[slot];
                if let Some((state, spare)) = state.worked(job, weapon, next.spare, now, crew) {
                    let next = next.to_mut();
                    next.weapons[slot] = state;
                    next.spare = spare;
                }
            }
        }
        match next {
            Cow::Owned(next) => Some(next),
            Cow::Borrowed(_) => None,
        }
    }

    /// `self`, which a peer sent, is one a tank with `weapons`, in slot order, that set out with
    /// `carried` spare rounds can be in: no change of a belt adds to them.
    pub(crate) fn admit<'a>(
        &self,
        weapons: impl ExactSizeIterator<Item = &'a Weapon>,
        carried: u32,
    ) -> Result<(), ForeignGate> {
        if self.spare > carried {
            return Err(ForeignGate::Spare {
                rounds: self.spare,
                carried,
            });
        }
        let (sent, held) = (self.weapons.len(), weapons.len());
        if sent != held {
            return Err(ForeignGate::Weapons { sent, held });
        }
        for (state, weapon) in self.weapons.iter().zip(weapons) {
            match (state, &weapon.fire_cycle) {
                (WeaponGateState::Shells(supply), FireCycle::Single(racks)) => {
                    supply.admit(racks, weapon.rounds.len())?;
                }
                (WeaponGateState::Belt(belt), FireCycle::Automatic { unit, .. }) => {
                    if belt.rounds > *unit {
                        return Err(ForeignGate::Belt {
                            rounds: belt.rounds,
                            holds: *unit,
                        });
                    }
                }
                _ => return Err(ForeignGate::Feed),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::Group;

    fn at(tick: u32) -> SimTick {
        SimTick::new(tick)
    }

    fn group(places: u16, load: u32) -> PlaceGroup {
        PlaceGroup {
            places,
            load: TickSpan::of(load),
        }
    }

    fn only(part: Part) -> Requirement {
        vec![Group::Single(part)]
    }

    /// Fixture: a refill of 30 ticks.
    fn refill() -> Refill {
        Refill {
            span: TickSpan::of(30),
            by: only(Part::Loader),
        }
    }

    /// Fixture: 3 ready places of 20 ticks, 5 further back of 34.
    fn racks() -> Racks {
        Racks::new(vec![group(3, 20), group(5, 34)], Some(refill())).unwrap()
    }

    /// A supply and the tick it stands at.
    struct Gun {
        racks: Racks,
        supply: ShellSupply,
        now: u32,
        /// What the loader works at: the full rate until a test says otherwise.
        rate: f32,
    }

    impl Gun {
        fn with(load: &[u16]) -> Self {
            let racks = racks();
            Self {
                supply: ShellSupply::stowed(&racks, load),
                racks,
                now: 0,
                rate: 1.0,
            }
        }

        fn tick(&mut self) {
            self.now += 1;
            let (now, mut crew) = (at(self.now), CrewAtWork::new(|_| self.rate));
            let load = only(Part::Loader);
            if let Some(next) = self.supply.loaded(&self.racks, &load, now, &mut crew) {
                self.supply = next;
            }
            if let Some(next) = self.supply.refilled(&self.racks, now, &mut crew) {
                self.supply = next;
            }
        }

        fn run(&mut self, ticks: u32) {
            for _ in 0..ticks {
                self.tick();
            }
        }

        fn fire(&mut self) {
            self.supply = self.supply.fired(&self.racks, at(self.now), self.rate);
        }

        /// Shells in each group.
        fn lying(&self) -> Vec<usize> {
            lying(&self.supply, &self.racks)
        }

        fn pick(&mut self, kind: u8) {
            let now = at(self.now);
            if let Some(next) = self.supply.picked(&self.racks, now, kind, self.rate) {
                self.supply = next;
            }
        }

        /// Ticks until a shell is in the gun.
        fn ticks_to_load(&mut self) -> u32 {
            let from = self.now;
            while self.supply.chambered().is_none() {
                assert!(
                    self.now < from + 1000,
                    "nothing is loaded: {:?}",
                    self.supply
                );
                self.tick();
            }
            self.now - from
        }
    }

    fn lying(supply: &ShellSupply, racks: &Racks) -> Vec<usize> {
        let groups = 0..racks.groups.len();
        groups
            .map(|group| supply.lying_in(racks, group).count())
            .collect()
    }

    /// The law indexes the first group and moves shells only where somebody refills, so places it
    /// cannot work with are refused with the sheet's field to fix.
    #[test]
    fn places_the_law_cannot_work_with_are_refused() {
        let two = || vec![group(3, 20), group(5, 34)];
        for (groups, refill, named) in [
            (vec![], None, "places: 0 groups"),
            (
                vec![group(3, 20), group(0, 34)],
                Some(refill()),
                "places[1].racks",
            ),
            (
                vec![group(3, 20), group(5, 20)],
                Some(refill()),
                "places[1].load_secs",
            ),
            (two(), None, "refill: none beside several"),
            (vec![group(3, 20)], Some(refill()), "refill: one beside one"),
        ] {
            let err = Racks::new(groups, refill).expect_err(named);
            assert!(err.contains(named), "{named}: {err}");
        }
    }

    /// The game's damage model: no play of shots, picks, hits on the places, pauses and crews
    /// coming and going makes a shell or lets one vanish: every state is one a client admits, and
    /// every shell the tank set out with is fired or lost, once. A loaded gun stays loaded while
    /// nobody can load, whatever is picked. The play reaches the refill: shells are carried
    /// forward, some are in hand when the shell in the gun is taken out, and some when the last one
    /// further back is lost. A shell is never taken out to load its own kind, though the kind picked
    /// in its place is lost meanwhile. Whoever feels the hits sees each loss and takes no shot for
    /// one.
    #[test]
    fn every_shell_is_fired_or_lost_once_whatever_is_played() {
        let load = [4, 3, 1];
        let (mut carried, mut broken_off, mut left_in, mut none_to_carry) = (0, 0, 0, 0);
        let mut turned_back = 0;
        for seed in 1..400_u32 {
            let mut gun = Gun::with(&load);
            let mut spent = [0; 3];
            // Fixture: xorshift32, a fixed play for every seed. Seeds next to each other start
            // alike, so they are spread over its states first.
            let mut state = seed.wrapping_mul(0x9E37_79B9);
            let mut roll = |sides: u32| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state % sides
            };
            let mut quiet = 0;
            while gun.supply.breech != Breech::Empty {
                assert!(gun.now < 20_000, "seed {seed}: the gun is stuck");
                let before = gun.supply.clone();
                let (mut shot, mut lost) = (false, false);
                let to_no_use = |supply: &ShellSupply| {
                    matches!(supply.breech, Breech::Loading { shell, way: Way::Out, .. }
                        if shell.kind == supply.next)
                };
                if roll(150) == 0
                    && let Some(next) =
                        (gun.supply).lost(roll(8) as usize, |shells| roll(shells as u32) as usize)
                {
                    for (spent, (had, has)) in
                        spent.iter_mut().zip(before.left.iter().zip(&next.left))
                    {
                        *spent += had - has;
                    }
                    none_to_carry +=
                        u32::from(before.refilling() && next.refillable(&gun.racks).is_none());
                    turned_back += u32::from(to_no_use(&next));
                    lost = true;
                    gun.supply = next;
                }
                if quiet > 0 {
                    quiet -= 1;
                } else {
                    match roll(40) {
                        0..3 => {
                            let kind = roll(3) as u8;
                            let swap = before.chambered().is_some_and(|loaded| loaded != kind)
                                && before.next() == kind;
                            left_in += u32::from(swap && gun.rate == 0.0);
                            gun.pick(kind);
                        }
                        3 => gun.rate = [0.0, 0.4, 1.0][roll(3) as usize],
                        4..8 => {
                            if let Some(kind) = gun.supply.chambered() {
                                spent[usize::from(kind)] += 1;
                                gun.fire();
                                shot = true;
                            }
                        }
                        8 => quiet = law().rest.raw() + roll(80),
                        _ => {}
                    }
                    let taken_out =
                        matches!(gun.supply.breech, Breech::Loading { was_in, .. } if was_in);
                    broken_off += u32::from(before.refilling() && taken_out);
                }
                gun.tick();
                assert!(
                    gun.rate > 0.0
                        || shot
                        || gun.supply.chambered().is_some() == before.chambered().is_some(),
                    "seed {seed}: nobody can load, and the gun went from {before:?} to {:?}",
                    gun.supply
                );
                assert!(
                    !to_no_use(&gun.supply),
                    "seed {seed}: from {before:?} to {:?}",
                    gun.supply
                );
                assert_eq!(
                    gun.supply.lost_since(&before),
                    lost,
                    "seed {seed}: from {before:?} to {:?}",
                    gun.supply
                );
                let ready = |supply: &ShellSupply| lying(supply, &gun.racks)[0];
                carried += u32::from(before.refilling() && ready(&gun.supply) > ready(&before));
                gun.supply
                    .admit(&gun.racks, load.len())
                    .unwrap_or_else(|error| panic!("seed {seed}: {error}: {:?}", gun.supply));
            }
            assert_eq!(spent, load, "seed {seed}");
        }
        let reached = [carried, broken_off, left_in, none_to_carry, turned_back];
        assert!(!reached.contains(&0), "the play misses a case: {reached:?}");
    }

    /// Shells lie in the fast group first, and a load takes as long as the group it comes from. A
    /// group empties from its end, so loading leaves no gap in a rack.
    #[test]
    fn the_ready_shells_go_first_and_then_loading_is_slower() {
        let mut gun = Gun::with(&[8]);
        assert_eq!(gun.lying(), [3, 4]);
        let loads: Vec<_> = (0..7)
            .map(|_| {
                let before = gun.supply.clone();
                gun.fire();
                let taken = (0..8).find(|&at| before.lies_in(at) && !gun.supply.lies_in(at));
                (taken.unwrap(), gun.ticks_to_load())
            })
            .collect();
        let near = [(2, 20), (1, 20), (0, 20)];
        let far = [(6, 34), (5, 34), (4, 34), (3, 34)];
        assert_eq!(loads, [&near[..], &far].concat());
        gun.fire();
        assert_eq!(gun.supply.breech, Breech::Empty);
    }

    /// The first pick of another kind marks the next load and leaves the gun loaded; the second
    /// takes the shell out, back to where it came from, and loads the kind picked.
    #[test]
    fn the_second_pick_swaps_the_shell_in_the_gun() {
        let mut gun = Gun::with(&[2, 2]);
        gun.pick(1);
        assert_eq!((gun.supply.chambered(), gun.supply.next()), (Some(0), 1));
        gun.pick(1);
        assert_eq!(gun.supply.chambered(), None);
        let undone = law().undone(TickSpan::of(20)).raw();
        assert_eq!(gun.ticks_to_load(), undone + 20);
        assert_eq!(gun.supply.chambered(), Some(1));
        assert_eq!(gun.supply.left(), [2, 2], "no shell is spent");
    }

    /// A change of mind while loading undoes what was done, and taking it back goes on from there:
    /// turned round and back within a tick, a load ends on the tick it would have. Fixture: 12 of a
    /// load's 20 ticks done.
    #[test]
    fn a_load_turned_round_and_back_goes_on_from_where_it_is() {
        let undone = f64::from(law().undone(TickSpan::of(20)).raw());
        for away in [0, 3] {
            let mut gun = Gun::with(&[3, 1]);
            gun.fire();
            gun.run(12);
            gun.pick(1);
            gun.run(away);
            gun.pick(0);
            let left = 8.0 + 20.0 * f64::from(away) / undone;
            assert_eq!(gun.ticks_to_load(), left.ceil() as u32, "{away} undone");
            assert_eq!(gun.supply.chambered(), Some(0));
        }
    }

    /// Work done stays done: a load that waits for a loader ends as many ticks later as it waited,
    /// and a slower loader takes the rest at their own pace. Fixture: 32 ticks of work, 8 done at
    /// the full rate, 10 waited, the rest at a quarter.
    #[test]
    fn a_load_keeps_what_was_done_through_waiting_and_a_slower_loader() {
        let span = TickSpan::of(32);
        let work = CrewWork::begun(at(0), 1.0)
            .served(at(8), span, 0.0)
            .served(at(18), span, 0.25);
        assert!(!work.due(at(18 + 24 * 4 - 1), span));
        assert!(work.due(at(18 + 24 * 4), span));
        assert_eq!(work.served(at(40), span, 0.25), work, "nothing is sent");
    }

    /// A tick count wraps in a long-running server: work counts across it, and a client whose clock
    /// stands before the start sees none done.
    #[test]
    fn work_counts_across_the_clocks_wrap_and_never_before_its_start() {
        let span = TickSpan::of(8);
        let work = CrewWork::begun(at(u32::MAX - 3), 1.0);
        assert_eq!(work.left(at(u32::MAX - 9), span), LoadShare::WHOLE);
        assert_eq!(work.left(at(0), span).fraction(), 0.5);
        assert!(work.due(at(4), span));
    }

    /// With the gun loaded the loader rests, then fills the ready places one shell at a time; a
    /// shot breaks the shell under way off, and it counts where it came from.
    #[test]
    fn the_loader_fills_the_ready_places_after_a_rest() {
        let mut gun = Gun::with(&[8]);
        for _ in 0..2 {
            gun.fire();
            gun.ticks_to_load();
        }
        let rest = law().rest.raw();
        gun.run(rest + 29);
        assert_eq!(gun.lying(), [1, 4]);
        gun.run(1);
        assert_eq!(gun.lying(), [2, 3], "one shell carried forward");
        gun.run(29);
        gun.fire();
        assert_eq!(gun.lying(), [1, 3], "the second counts where it lay");
        gun.ticks_to_load();
        gun.run(rest + 2 * 30);
        assert_eq!(gun.lying(), [3, 1]);
        let full = gun.supply.clone();
        gun.run(100);
        assert_eq!(gun.supply, full, "a full rack leaves nothing to do");
    }

    /// The game's damage model: the shell being carried forward is lost with the place it counts
    /// in. With none left to carry the loader rests, and the player sees no refill go on.
    #[test]
    fn a_refill_ends_with_the_last_shell_further_back() {
        let mut gun = Gun::with(&[5]);
        gun.fire();
        gun.ticks_to_load();
        gun.run(law().rest.raw() + 10);
        assert!(gun.supply.refilling());
        gun.supply = gun.supply.lost(3, |_| 0).expect("the last one lies there");
        gun.run(1);
        assert!(!gun.supply.refilling());
        assert_eq!(gun.lying(), [2, 0]);
    }

    /// Whoever refills need not be all a load asks for: with the breech out of action a load waits,
    /// and shells are still carried forward to a loaded gun.
    #[test]
    fn a_refill_and_a_load_each_ask_for_their_own_crew() {
        let racks = racks();
        let load = [only(Part::Loader), only(Part::Breech)].concat();
        let run = |mut supply: ShellSupply| {
            for tick in 1..=(law().rest.raw() + refill().span.raw()) {
                let mut crew = CrewAtWork::new(|part| f32::from(part != Part::Breech));
                if let Some(next) = supply.loaded(&racks, &load, at(tick), &mut crew) {
                    supply = next;
                }
                if let Some(next) = supply.refilled(&racks, at(tick), &mut crew) {
                    supply = next;
                }
            }
            supply
        };
        let loaded = ShellSupply::stowed(&racks, &[8]);
        assert_eq!(run(loaded.fired(&racks, at(0), 1.0)).chambered(), None);
        let room_ahead = loaded.lost(2, |_| 0).expect("a ready shell lies there");
        assert_eq!(lying(&run(room_ahead), &racks), [3, 3]);
    }

    /// The pile the player reads: a shell leaves it when it is in the gun, not when it is fired
    /// after, and one taken out of the gun comes back when it lies there again.
    #[test]
    fn a_shell_on_its_way_in_still_counts_as_ready() {
        let mut gun = Gun::with(&[2, 1]);
        assert_eq!(gun.supply.ready(&gun.racks), 2);
        gun.fire();
        assert_eq!(gun.supply.ready(&gun.racks), 2);
        gun.ticks_to_load();
        assert_eq!(gun.supply.ready(&gun.racks), 1);
        gun.pick(1);
        gun.pick(1);
        assert_eq!(gun.supply.ready(&gun.racks), 1);
        gun.run(law().undone(TickSpan::of(20)).raw());
        assert_eq!(
            gun.supply.ready(&gun.racks),
            2,
            "back in its place, and the other in hand"
        );
    }

    /// The seconds the display shows are a promise the player times a shot by: whatever tick they
    /// are read on, and however fast the crew works, what they count down to is there when they
    /// have run out. Fixture: loads after the first shot, the last ready shell's and one from
    /// further back, each also undone first; and a shell carried forward.
    #[test]
    fn the_seconds_shown_run_out_when_the_shell_is_there() {
        let near = |what: &str, shown: &[(u32, f32)], end: u32| {
            assert!(shown.len() > 10, "{what}");
            for &(tick, secs) in shown {
                let left = TickSpan::of(end - tick).secs();
                assert!(
                    (secs - left).abs() <= 2.0 * TickSpan::ONE.secs(),
                    "{what}: {secs} s shown {left} s before"
                );
            }
        };
        for rate in [1.0, 0.5] {
            for (shots, undone) in [1, 3, 4].map(|n| [(n, false), (n, true)]).concat() {
                let mut gun = Gun::with(&[5, 1]);
                for shot in 0..shots {
                    if shot > 0 {
                        let next = gun.supply.view(&gun.racks, at(gun.now), 1.0).gun;
                        let GunView::Loaded {
                            next: Some(next), ..
                        } = next
                        else {
                            panic!("a shell is left: {next:?}");
                        };
                        assert_eq!(next.fetched, shot == 3, "shot {shot}");
                    }
                    gun.fire();
                    if shot + 1 < shots {
                        gun.ticks_to_load();
                    }
                }
                gun.run(7);
                if undone {
                    gun.pick(1);
                }
                gun.rate = rate;
                let mut shown = Vec::new();
                while gun.supply.chambered().is_none() {
                    gun.tick();
                    match gun.supply.view(&gun.racks, at(gun.now), rate).gun {
                        GunView::Loading {
                            secs: Some(secs), ..
                        } => shown.push((gun.now, secs)),
                        view => assert!(gun.supply.chambered().is_some(), "{view:?}"),
                    }
                }
                let what = format!("shot {shots}, undone {undone}, rate {rate}");
                near(&what, &shown, gun.now);
            }
            let mut gun = Gun::with(&[8]);
            gun.fire();
            gun.ticks_to_load();
            gun.rate = rate;
            let (ready, mut shown) = (gun.lying()[0], Vec::new());
            while gun.lying()[0] == ready {
                gun.tick();
                let view = gun.supply.view(&gun.racks, at(gun.now), rate);
                let secs = view.refill.and_then(|refilling| refilling.secs);
                shown.extend(secs.map(|secs| (gun.now, secs)));
            }
            near(&format!("refill, rate {rate}"), &shown, gun.now);
        }
    }

    /// A tank with a gun the loader loads, a machine gun of the loader's and one of the bow
    /// gunner's. Fixture: belts of 10 rounds, a round every 2 ticks, 40 ticks to change.
    struct Guns {
        weapons: [Weapon; 3],
        gate: WeaponGate,
        now: u32,
    }

    const COAX: usize = 1;
    const BOW: usize = 2;
    const UNIT: u32 = 10;
    const CHANGE: u32 = 40;

    impl Guns {
        fn with(load: u16, spare: u32) -> Self {
            let weapon = |fire_cycle, by| Weapon {
                name: String::new(),
                bore_length: 1.0,
                rounds: Vec::new(),
                fire_cycle,
                recoil: None,
                barrel: None,
                fire: Vec::new(),
                load: only(by),
                trigger: crate::spec::Trigger::Primary,
            };
            let belts = FireCycle::Automatic {
                cyclic: crate::sim_tick::StepInterval::steps(2),
                change: TickSpan::of(CHANGE),
                unit: UNIT,
                tracer_every: 0,
            };
            let weapons = [
                weapon(FireCycle::Single(racks()), Part::Loader),
                weapon(belts.clone(), Part::Loader),
                weapon(belts, Part::BowGunner),
            ];
            let stowed = |weapon: &Weapon| WeaponGateState::stowed(&weapon.fire_cycle, &[load]);
            Self {
                gate: WeaponGate {
                    weapons: weapons.iter().map(stowed).collect(),
                    spare,
                },
                weapons,
                now: 0,
            }
        }

        fn tick(&mut self, quality: impl Fn(Part) -> f32) {
            self.now += 1;
            let mut crew = CrewAtWork::new(quality);
            let next = (self.gate).worked(&self.weapons.each_ref(), at(self.now), &mut crew);
            if let Some(next) = next {
                self.gate = next;
            }
        }

        fn run(&mut self, ticks: u32) {
            for _ in 0..ticks {
                self.tick(|_| 1.0);
            }
        }

        /// Whether the gun in `slot` had a round to fire.
        fn fire(&mut self, slot: usize) -> bool {
            let (state, now) = (&self.gate.weapons[slot], at(self.now));
            let ready = state.chambered(now).is_some();
            if ready {
                self.gate.weapons[slot] = state.fired(&self.weapons[slot], now, |_| 1.0);
            }
            ready
        }

        fn supply(&self) -> &ShellSupply {
            match &self.gate.weapons[0] {
                WeaponGateState::Shells(supply) => supply,
                WeaponGateState::Belt(_) => unreachable!("a gun with shells"),
            }
        }

        fn belt(&mut self, slot: usize) -> &mut BeltGate {
            match &mut self.gate.weapons[slot] {
                WeaponGateState::Belt(belt) => belt,
                WeaponGateState::Shells(_) => unreachable!("a machine gun"),
            }
        }
    }

    /// The jobs the loader is at.
    fn at_work(guns: &mut Guns) -> u32 {
        let going = |work: CrewWork| u32::from(matches!(work, CrewWork::Running { .. }));
        let gun = match guns.supply().breech {
            Breech::Loading { work, .. }
            | Breech::Loaded {
                loader: Loader::Refilling { work },
                ..
            } => going(work),
            Breech::Loaded { .. } | Breech::Empty => 0,
        };
        gun + guns.belt(COAX).change.map_or(0, going)
    }

    /// No play of the three guns, with the crew coming and going, makes or loses a round, none is
    /// left when every gun has fallen silent, and at no tick is the loader at two jobs.
    #[test]
    fn every_belt_round_is_fired_once_and_nobody_does_two_jobs() {
        // Fixture: spare rounds that are no whole number of units.
        let (shells, spare) = (8, 47);
        for seed in 1..200_u32 {
            let mut guns = Guns::with(shells, spare);
            let mut state = seed;
            // Fixture: xorshift32, a fixed play for every seed.
            let mut roll = |sides: u32| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state % sides
            };
            let (mut fired, mut held, mut away) = ([0; 3], [false; 3], false);
            while fired.iter().sum::<u32>() < u32::from(shells) + 2 * UNIT + spare {
                assert!(guns.now < 40_000, "seed {seed}: {:?}", guns.gate);
                if roll(30) == 0 {
                    held[roll(3) as usize] ^= true;
                }
                if roll(200) == 0 {
                    away ^= true;
                }
                for slot in 0..3 {
                    fired[slot] += u32::from(held[slot] && guns.fire(slot));
                }
                guns.tick(|part| f32::from(!(away && part == Part::Loader)));
                assert!(at_work(&mut guns) <= 1, "seed {seed}: {:?}", guns.gate);
                let on = guns.belt(COAX).rounds + guns.belt(BOW).rounds;
                assert_eq!(
                    fired[COAX] + fired[BOW] + on + guns.gate.spare,
                    2 * UNIT + spare,
                    "seed {seed}"
                );
            }
        }
    }

    /// The loader sees to the gun first, then to the machine gun, then to the ready shells: a shot
    /// calls them from the belt, which starts over when the gun is loaded, the ready places wait for
    /// a rest after it, and a half-used belt calls them from there.
    #[test]
    fn the_loader_goes_from_the_gun_to_the_belt_to_the_ready_shells() {
        let mut guns = Guns::with(8, 100);
        // Long enough for the machine gun to count as quiet throughout.
        guns.run(law().quiet.raw());
        guns.fire(0);
        guns.run(20);
        assert!(guns.supply().chambered().is_some());
        guns.belt(COAX).rounds = 0;
        guns.run(CHANGE);
        assert_eq!(guns.belt(COAX).rounds, 0, "a tick short of its belt");
        guns.fire(0);
        guns.run(1);
        assert_eq!(guns.belt(COAX).change, None, "called to the gun");
        guns.run(19 + CHANGE);
        assert_eq!(guns.belt(COAX).rounds, 0, "it started over");
        guns.run(1);
        assert_eq!(guns.belt(COAX).rounds, UNIT);
        let rest = law().rest.raw();
        guns.run(rest);
        assert!(!guns.supply().refilling());
        guns.run(1);
        assert!(guns.supply().refilling());
        guns.belt(COAX).rounds = 1;
        guns.run(1);
        assert!(!guns.supply().refilling());
        guns.run(CHANGE);
        assert_eq!(guns.belt(COAX).rounds, UNIT);
    }

    /// In a lull the crew puts a whole belt on for a half-used one and lays the rest by. A shot
    /// before that breaks it off, and without a whole unit to spare the belt stays.
    #[test]
    fn a_half_used_belt_is_changed_in_a_lull() {
        let quiet = law().quiet.raw();
        let mut guns = Guns::with(1, 20);
        for _ in 0..6 {
            assert!(guns.fire(BOW));
            guns.run(2);
        }
        guns.run(quiet + CHANGE - 1);
        assert_eq!(guns.belt(BOW).rounds, 4);
        assert!(guns.fire(BOW), "the belt stays on until the next is there");
        assert_eq!(guns.belt(BOW).change, None);
        guns.run(2 + quiet + CHANGE);
        assert_eq!((guns.belt(BOW).rounds, guns.gate.spare), (UNIT, 13));

        // One whole unit for two guns: the one that does not get it keeps its rounds.
        guns.gate.spare = UNIT;
        guns.belt(COAX).rounds = 7;
        guns.belt(BOW).rounds = 4;
        guns.run(2 * (quiet + CHANGE));
        let on = [COAX, BOW].map(|slot| guns.belt(slot).rounds);
        let left = guns.gate.spare;
        assert!(
            (on, left) == ([UNIT, 4], 7) || (on, left) == ([7, UNIT], 4),
            "{on:?}, {left} to spare"
        );
        guns.belt(BOW).rounds = 0;
        guns.run(CHANGE + 1);
        assert_eq!((guns.belt(BOW).rounds, guns.gate.spare), (left, 0));
    }

    /// Outside input: a supply the tank's gun cannot be in is refused where it is read, since the
    /// law and the display index by it.
    #[test]
    fn a_supply_the_gun_cannot_be_in_is_refused() {
        type Edit = fn(&mut ShellSupply);
        // One place more than a byte has bits.
        let racks = Racks::new(vec![group(3, 20), group(6, 34)], Some(refill())).unwrap();
        let stowed = ShellSupply::stowed(&racks, &[4, 0, 2]);
        assert_eq!(stowed.admit(&racks, 3), Ok(()));
        let places = ForeignGate::Places { held: 9 };
        let cases: [(ForeignGate, Edit); 9] = [
            (places.clone(), |s| s.lying.0.truncate(1)),
            (places.clone(), |s| s.lying.0.push(0)),
            (places, |s| {
                s.lying.set(4, false);
                s.lying.set(9, true);
            }),
            (ForeignGate::Kinds { sent: 4, held: 3 }, |s| s.left.push(0)),
            (
                ForeignGate::Uncounted {
                    lying: 4,
                    out: 1,
                    left: 6,
                },
                |s| s.lying.set(4, false),
            ),
            (
                ForeignGate::Uncounted {
                    lying: 6,
                    out: 0,
                    left: 6,
                },
                |s| {
                    s.lying.set(5, true);
                    s.breech = Breech::Empty;
                },
            ),
            (ForeignGate::NoneOfKind(1), |s| s.next = 1),
            (ForeignGate::NoneOfKind(3), |s| {
                let loader = Loader::Resting { since: at(0) };
                let shell = Shell { kind: 3, from: 0 };
                s.breech = Breech::Loaded { shell, loader };
            }),
            (ForeignGate::NoSuchGroup(2), |s| {
                let loader = Loader::Resting { since: at(0) };
                let shell = Shell { kind: 0, from: 2 };
                s.breech = Breech::Loaded { shell, loader };
            }),
        ];
        for (refusal, edit) in cases {
            let mut sent = stowed.clone();
            edit(&mut sent);
            assert_eq!(sent.admit(&racks, 3), Err(refusal));
        }
    }

    /// Outside input: a rate or a share of work that no crew works at is refused as it is read.
    #[test]
    fn work_no_crew_could_do_is_refused() {
        for rate in [0.0, -0.5, 1.5, f32::NAN] {
            let wire = postcard::to_allocvec(&rate).unwrap();
            assert!(postcard::from_bytes::<LoadRate>(&wire).is_err(), "{rate}");
        }
        let share = |units: u64| {
            postcard::from_bytes::<LoadShare>(&postcard::to_allocvec(&units).unwrap()).is_ok()
        };
        assert!(share(LoadShare::WHOLE.0) && !share(LoadShare::WHOLE.0 + 1));
    }
}
