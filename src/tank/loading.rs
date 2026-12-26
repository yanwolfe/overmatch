//! How shells and belts get to a gun: the rule of `.agents/docs/design/loading.md` as pure state.
//!
//! [`ShellSupply`] is a gun loaded shell by shell, [`BeltGate`] one fed by a belt, and
//! [`WeaponGateState`] either. The server steps them (`crate::shooting`) and sends them to the
//! tank's own player alone. A client steps nothing: it reads them at its own clock
//! ([`ShellSupply::view`]).
//!
//! Every step gives the state that follows, or `None` when nothing changes, so an unchanged state
//! is never sent again. A job is stored as what was left of it at one tick and the rate it goes on
//! at: its progress is worked out from the clock.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::model::Weapon;
use crate::damage::Requirement;
use crate::provenance::Sourced;
use crate::sim_tick::{SimTick, TickSpan};
use crate::spec::FireCycle;

/// The laws every tank shares, from `assets/shooting.ron`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoadingLaw {
    /// Taking a shell back out goes this many times as fast as it went in.
    undo_speed: Sourced<f32>,
    /// How long a loader stands idle before starting on the ready shells (s).
    rest_secs: Sourced<f64>,
}

impl LoadingLaw {
    /// Why the law cannot run, naming the field.
    pub(crate) fn check(&self) -> Result<(), String> {
        let undo = self.undo_speed.0;
        if !undo.is_finite() || undo < 1.0 {
            return Err(format!(
                "loading.undo_speed must be finite and >= 1 (got {undo}): undoing a load never \
                 takes longer than making it"
            ));
        }
        TickSpan::from_secs(self.rest_secs.0)
            .map(|_| ())
            .map_err(|err| format!("loading.rest_secs: {err}"))
    }

    /// How long taking a shell out takes when it takes `load` to put in.
    fn undone(&self, load: TickSpan) -> TickSpan {
        let ticks = (f64::from(load.raw()) / f64::from(self.undo_speed.0)).ceil();
        TickSpan::of(ticks as u32)
    }

    fn rest(&self) -> TickSpan {
        TickSpan::from_secs(self.rest_secs.0).expect("the shipped law is checked where it loads")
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
/// first. The sheet's gate (`crate::spec`) holds what the law relies on: at least one group, each
/// slower to load from than the one before it, and a refill exactly when there is something to
/// refill from.
#[derive(Clone, Debug, PartialEq)]
pub struct Racks {
    pub groups: Vec<PlaceGroup>,
    pub refill: Option<Refill>,
}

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
    /// One group with room for any load, `load` to load from: a gun with no further places.
    #[cfg(test)]
    pub(crate) fn one_group(load: TickSpan) -> Self {
        Self {
            groups: vec![PlaceGroup {
                places: u16::MAX,
                load,
            }],
            refill: None,
        }
    }

    fn load(&self, group: u8) -> TickSpan {
        self.groups
            .get(usize::from(group))
            .expect("a supply's groups are its sheet's, and peers with other sheets are refused")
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
}

/// One gun's shells: the one in the gun, the ones in their places, and the loader's work.
///
/// Invariant, checked where it is decoded: the shells in the groups, in hand and in the gun are
/// together the shells left of every kind. Which kind lies in which place is not known.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "ShellSupplyWire")]
pub struct ShellSupply {
    /// Shells lying in each group.
    lying: Vec<u16>,
    /// Shells left of each kind, the one in the gun or in hand among them.
    left: Vec<u16>,
    /// The kind the next load takes. There is a shell of it while there is a shell of any.
    next: u8,
    breech: Breech,
}

#[derive(Deserialize)]
struct ShellSupplyWire {
    lying: Vec<u16>,
    left: Vec<u16>,
    next: u8,
    breech: Breech,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ShellSupplyError {
    Uncounted { out: u32, lying: u32, left: u32 },
    NoSuchKind(u8),
    NoSuchGroup(u8),
}

impl std::fmt::Display for ShellSupplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Uncounted { out, lying, left } => write!(
                f,
                "{lying} shells in their places and {out} out of them are not the {left} left"
            ),
            Self::NoSuchKind(kind) => write!(f, "no kind {kind} is counted"),
            Self::NoSuchGroup(group) => write!(f, "no group {group} is counted"),
        }
    }
}

impl TryFrom<ShellSupplyWire> for ShellSupply {
    type Error = ShellSupplyError;
    fn try_from(wire: ShellSupplyWire) -> Result<Self, Self::Error> {
        let sum = |counts: &[u16]| counts.iter().map(|&count| u32::from(count)).sum::<u32>();
        let shell = match wire.breech {
            Breech::Loaded { shell, .. } | Breech::Loading { shell, .. } => Some(shell),
            Breech::Empty => None,
        };
        let (lying, left) = (sum(&wire.lying), sum(&wire.left));
        let out = u32::from(shell.is_some());
        if lying + out != left {
            return Err(ShellSupplyError::Uncounted { out, lying, left });
        }
        for kind in shell.map(|shell| shell.kind).into_iter().chain([wire.next]) {
            if usize::from(kind) >= wire.left.len() {
                return Err(ShellSupplyError::NoSuchKind(kind));
            }
        }
        if let Some(Shell { from, .. }) = shell
            && usize::from(from) >= wire.lying.len()
        {
            return Err(ShellSupplyError::NoSuchGroup(from));
        }
        Ok(Self {
            lying: wire.lying,
            left: wire.left,
            next: wire.next,
            breech: wire.breech,
        })
    }
}

/// Whose work the present job is.
enum Task<'a> {
    Load,
    Refill(&'a Refill),
}

impl ShellSupply {
    /// A tank as it goes into battle with `load` shells of each kind: one of the first kind in the
    /// gun, the first group filled first. The sheet's gate holds the load to the places.
    pub fn stowed(racks: &Racks, load: &[u16]) -> Self {
        let mut supply = Self {
            lying: vec![0; racks.groups.len()],
            left: load.to_vec(),
            next: 0,
            breech: Breech::Empty,
        };
        supply.pass_over_what_ran_out();
        let shells = load.iter().map(|&count| u32::from(count)).sum::<u32>();
        let Some(mut rest) = shells.checked_sub(1) else {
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
        for (lying, group) in supply.lying.iter_mut().zip(&racks.groups) {
            *lying = u16::try_from(rest).unwrap_or(u16::MAX).min(group.places);
            rest -= u32::from(*lying);
        }
        assert_eq!(rest, 0, "the sheet's gate refuses more shells than places");
        supply
    }

    /// The kind of the shell in the gun.
    pub fn chambered(&self) -> Option<u8> {
        match self.breech {
            Breech::Loaded { shell, .. } => Some(shell.kind),
            Breech::Loading { .. } | Breech::Empty => None,
        }
    }

    /// The kind the next load takes.
    pub fn next(&self) -> u8 {
        self.next
    }

    /// Shells left of each kind, the one in the gun or in hand among them.
    #[cfg_attr(not(test), expect(dead_code, reason = "the loading display reads it"))]
    pub fn left(&self) -> &[u16] {
        &self.left
    }

    /// Shells lying in each group.
    #[cfg_attr(not(test), expect(dead_code, reason = "the loading display reads it"))]
    pub fn lying(&self) -> &[u16] {
        &self.lying
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "the loading display reads it"))]
    pub fn breech(&self) -> Breech {
        self.breech
    }

    fn task<'a>(&self, racks: &'a Racks) -> Option<Task<'a>> {
        match self.breech {
            Breech::Loading { .. } => Some(Task::Load),
            Breech::Loaded { .. } => self.refillable(racks).map(|_| {
                Task::Refill(
                    racks
                        .refill
                        .as_ref()
                        .expect("the sheet's gate gives several groups a refill"),
                )
            }),
            Breech::Empty => None,
        }
    }

    /// The group the next refill takes a shell from, while the first has room.
    fn refillable(&self, racks: &Racks) -> Option<usize> {
        if self.lying[0] >= racks.groups[0].places {
            return None;
        }
        (1..self.lying.len()).find(|&group| self.lying[group] > 0)
    }

    fn with(&self, breech: Breech) -> Self {
        Self {
            breech,
            ..self.clone()
        }
    }

    /// One tick of the loader's work, each job served at `rate`.
    fn stepped(&self, racks: &Racks, now: SimTick, rate: impl Fn(&Task) -> f32) -> Option<Self> {
        let task = self.task(racks)?;
        let rate = rate(&task);
        match (self.breech, task) {
            (
                Breech::Loading {
                    shell,
                    was_in,
                    way,
                    work,
                },
                Task::Load,
            ) => {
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
                        next.load_next(now, rate);
                        next
                    }
                })
            }
            (
                Breech::Loaded {
                    shell,
                    loader: Loader::Resting { since },
                },
                Task::Refill(_),
            ) => (rate > 0.0 && now.has_reached(since.after(law().rest()))).then(|| {
                self.with(Breech::Loaded {
                    shell,
                    loader: Loader::Refilling {
                        work: CrewWork::begun(now, rate),
                    },
                })
            }),
            (
                Breech::Loaded {
                    shell,
                    loader: Loader::Refilling { work },
                },
                Task::Refill(&Refill { span, .. }),
            ) => {
                let served = work.served(now, span, rate);
                if !served.due(now, span) {
                    return (served != work).then(|| {
                        self.with(Breech::Loaded {
                            shell,
                            loader: Loader::Refilling { work: served },
                        })
                    });
                }
                let from = self.refillable(racks).expect("read by its task above");
                let mut next = self.clone();
                next.lying[from] -= 1;
                next.lying[0] += 1;
                next.breech = Breech::Loaded {
                    shell,
                    loader: if next.refillable(racks).is_some() {
                        Loader::Refilling {
                            work: CrewWork::begun(now, rate),
                        }
                    } else {
                        Loader::Resting { since: now }
                    },
                };
                Some(next)
            }
            _ => unreachable!("the task is read off this breech"),
        }
    }

    /// The shell in the gun is fired, and the next load begins at `rate`. A refill breaks off.
    fn fired(&self, now: SimTick, rate: f32) -> Self {
        let kind = self
            .chambered()
            .expect("a gun fires the shell in it, read in the same tick");
        let mut next = self.clone();
        next.left[usize::from(kind)] -= 1;
        next.pass_over_what_ran_out();
        next.load_next(now, rate);
        next
    }

    /// The player picks `kind`, one of the tank's. A kind that has run out changes nothing.
    ///
    /// While a shell is on its way, picking another kind takes it back out from where it is, and
    /// picking its own kind again turns it round. With a shell in the gun the first pick only
    /// marks the next load; the second takes the shell out. A shell goes back where it came from,
    /// so changing one's mind is never faster than waiting.
    fn picked(&self, racks: &Racks, now: SimTick, kind: u8, rate: f32) -> Option<Self> {
        if self.left[usize::from(kind)] == 0 {
            return None;
        }
        let mut next = self.clone();
        next.next = kind;
        match self.breech {
            Breech::Loading {
                shell,
                was_in,
                way,
                work,
            } => {
                let wanted = if kind == shell.kind {
                    Way::In
                } else {
                    Way::Out
                };
                if wanted != way {
                    next.breech = Breech::Loading {
                        shell,
                        was_in,
                        way: wanted,
                        work: work.turned(now, racks.span(shell.from, way)),
                    };
                }
            }
            Breech::Loaded { shell, .. } if kind == self.next && kind != shell.kind => {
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

    /// A shell goes back to the group it came from, or the next one further back with room.
    fn put_back(&mut self, racks: &Racks, from: u8) {
        let group = (usize::from(from)..self.lying.len())
            .find(|&group| self.lying[group] < racks.groups[group].places)
            .expect(
                "a tank holds no more shells than places, and only the first group is refilled",
            );
        self.lying[group] += 1;
    }

    /// Takes a shell of the next kind from the fastest group that has one.
    fn load_next(&mut self, now: SimTick, rate: f32) {
        self.breech = match self.lying.iter().position(|&count| count > 0) {
            Some(group) => {
                self.lying[group] -= 1;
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
    /// now would be served at. Who does a job is in the tank's data: the weapon's `load`
    /// requirement, and the refill's own.
    #[cfg_attr(not(test), expect(dead_code, reason = "the loading display reads it"))]
    pub fn view(&self, racks: &Racks, now: SimTick, load: f32) -> LoadView {
        // The next load, once `back` more shells lie in their group.
        let after = |back: Option<u8>| {
            let lying = self.lying.iter().position(|&count| count > 0);
            let back = back.map(usize::from);
            let group = lying.into_iter().chain(back).min()?;
            (load > 0.0).then(|| racks.groups[group].load.secs() / load)
        };
        let gun = match self.breech {
            Breech::Empty => GunView::Empty,
            Breech::Loaded { .. } => GunView::Loaded { next: after(None) },
            Breech::Loading {
                shell, way, work, ..
            } => {
                let span = racks.span(shell.from, way);
                let whole = racks.load(shell.from).secs();
                let left = work.left(now, span).fraction();
                let to_go = work.secs(now, span);
                GunView::Loading {
                    way,
                    progress: match way {
                        Way::In => 1.0 - left,
                        Way::Out => left,
                    },
                    fetching: 1.0 - racks.groups[0].load.secs() / whole,
                    secs: match way {
                        Way::In => to_go,
                        Way::Out => to_go.zip(after(Some(shell.from))).map(|(a, b)| a + b),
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
            ) => Some(RefillView {
                progress: 1.0 - work.left(now, *span).fraction(),
                secs: work.secs(now, *span),
            }),
            _ => None,
        };
        LoadView { gun, refill }
    }

    /// The ready shells to show: a shell on its way into the gun keeps its place until it is in,
    /// and one on its way out shows again when it is back.
    #[cfg_attr(not(test), expect(dead_code, reason = "the loading display reads it"))]
    pub fn ready(&self) -> u16 {
        let in_hand = matches!(
            self.breech,
            Breech::Loading {
                shell: Shell { from: 0, .. },
                was_in: false,
                ..
            }
        );
        self.lying[0] + u16::from(in_hand)
    }
}

/// A gun's loading at one instant ([`ShellSupply::view`]).
#[cfg_attr(not(test), expect(dead_code, reason = "the loading display reads it"))]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LoadView {
    pub gun: GunView,
    /// The refill going on. One that ends with the first group full leaves a resting loader.
    pub refill: Option<RefillView>,
}

#[cfg_attr(not(test), expect(dead_code, reason = "the loading display reads it"))]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum GunView {
    /// Nothing in the gun, and nothing left to load.
    Empty,
    /// A shell in the gun; `next` is what the next load will take (s), if there is one and
    /// somebody to do it.
    Loaded { next: Option<f32> },
    Loading {
        way: Way,
        /// 0 at the shell's place, 1 in the gun, whichever way it goes.
        progress: f32,
        /// The part of the way, from its place, that a ready shell does not have.
        fetching: f32,
        /// Until a shell is in the gun (s), a load undone first counting both ways; `None` while
        /// nobody can do it.
        secs: Option<f32>,
    },
}

#[cfg_attr(not(test), expect(dead_code, reason = "the loading display reads it"))]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RefillView {
    pub progress: f32,
    /// Until this shell lies ready (s); `None` while nobody can do it.
    pub secs: Option<f32>,
}

/// A belt-fed gun: the rounds on it, the tick its mechanism has cycled by, and the change of a dry
/// belt.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct BeltGate {
    pub rounds: u32,
    pub cycled: SimTick,
    pub change: Option<CrewWork>,
}

impl BeltGate {
    /// Seconds until the change of the belt, which takes `swap`, is done; `None` while there is
    /// none or nobody can go on with it.
    pub fn change_secs(&self, swap: TickSpan, now: SimTick) -> Option<f32> {
        self.change?.secs(now, swap)
    }
}

/// One weapon's eligibility to fire, and what it fires from.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum WeaponGateState {
    Shells(ShellSupply),
    Belt(BeltGate),
}

/// A weapon's gate is of its fire cycle's kind.
const OF_ITS_CYCLE: &str = "a weapon's gate is built from its own fire cycle at spawn, and peers \
                            with other sheets are refused";

impl WeaponGateState {
    /// The gate a weapon spawns with: loaded, with `load` shells of each kind, or a full belt.
    pub fn stowed(cycle: &FireCycle, load: &[u16]) -> Self {
        match cycle {
            FireCycle::Single(racks) => Self::Shells(ShellSupply::stowed(racks, load)),
            FireCycle::Automatic { belt_size, .. } => Self::Belt(BeltGate {
                rounds: *belt_size,
                cycled: SimTick::new(0),
                change: None,
            }),
        }
    }

    /// The round the weapon would fire at `now`, by index into [`Weapon::rounds`]; `None` while it
    /// has none to fire. A belt is of one round.
    pub fn chambered(&self, now: SimTick) -> Option<u8> {
        match self {
            Self::Shells(supply) => supply.chambered(),
            Self::Belt(belt) => (belt.rounds > 0 && now.has_reached(belt.cycled)).then_some(0),
        }
    }

    /// One tick of the crew's work on the weapon, each requirement served at `rate`.
    pub fn stepped(
        &self,
        weapon: &Weapon,
        now: SimTick,
        rate: impl Fn(&Requirement) -> f32,
    ) -> Option<Self> {
        match (self, &weapon.fire_cycle) {
            (Self::Shells(supply), FireCycle::Single(racks)) => supply
                .stepped(racks, now, |task| {
                    rate(match task {
                        Task::Load => &weapon.load,
                        Task::Refill(refill) => &refill.by,
                    })
                })
                .map(Self::Shells),
            (
                Self::Belt(belt),
                FireCycle::Automatic {
                    belt_size, swap, ..
                },
            ) => {
                let work = belt.change?.served(now, *swap, rate(&weapon.load));
                let next = if work.due(now, *swap) {
                    BeltGate {
                        rounds: *belt_size,
                        change: None,
                        ..*belt
                    }
                } else {
                    BeltGate {
                        change: Some(work),
                        ..*belt
                    }
                };
                (next != *belt).then_some(Self::Belt(next))
            }
            _ => panic!("{OF_ITS_CYCLE}"),
        }
    }

    /// The weapon has fired the round [`Self::chambered`] named: what that leaves, and the load it
    /// starts.
    pub fn fired(&self, weapon: &Weapon, now: SimTick, rate: impl Fn(&Requirement) -> f32) -> Self {
        match (self, &weapon.fire_cycle) {
            (Self::Shells(supply), FireCycle::Single(_)) => {
                Self::Shells(supply.fired(now, rate(&weapon.load)))
            }
            (Self::Belt(belt), FireCycle::Automatic { cyclic, .. }) => {
                let rounds = belt
                    .rounds
                    .checked_sub(1)
                    .expect("a gun fires off a belt with rounds on it, read in the same tick");
                Self::Belt(BeltGate {
                    rounds,
                    // At least one tick: one round never fires twice.
                    cycled: now.after(cyclic.at_least_one()),
                    change: (rounds == 0).then(|| CrewWork::begun(now, rate(&weapon.load))),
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
            cycled: SimTick::new(0),
            change: None,
        })
    }
}

/// Every weapon slot's gate, in name-sorted slot order. The server owns it and replicates it to the
/// tank's own player alone.
#[derive(Component, Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct WeaponGate {
    pub weapons: Vec<WeaponGateState>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(tick: u32) -> SimTick {
        SimTick::new(tick)
    }

    /// Fixture: 3 ready places of 20 ticks, 5 further back of 34, a refill of 30.
    fn racks() -> Racks {
        let group = |places, load| PlaceGroup {
            places,
            load: TickSpan::of(load),
        };
        Racks {
            groups: vec![group(3, 20), group(5, 34)],
            refill: Some(Refill {
                span: TickSpan::of(30),
                by: Vec::new(),
            }),
        }
    }

    /// A supply and the tick it stands at, stepped at the full rate.
    struct Gun {
        racks: Racks,
        supply: ShellSupply,
        now: u32,
    }

    impl Gun {
        fn with(load: &[u16]) -> Self {
            let racks = racks();
            Self {
                supply: ShellSupply::stowed(&racks, load),
                racks,
                now: 0,
            }
        }

        fn tick(&mut self, rate: f32) {
            self.now += 1;
            if let Some(next) = self.supply.stepped(&self.racks, at(self.now), |_| rate) {
                self.supply = next;
            }
        }

        fn fire(&mut self) {
            self.supply = self.supply.fired(at(self.now), 1.0);
        }

        fn pick(&mut self, kind: u8) {
            if let Some(next) = self.supply.picked(&self.racks, at(self.now), kind, 1.0) {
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
                self.tick(1.0);
            }
            self.now - from
        }
    }

    /// No play of shots, picks and crews coming and going makes or loses a shell: every state is
    /// one the wire admits (its check sums the shells), no group holds more than its places, the
    /// next load names a kind there is, and every shell the tank set out with is fired once.
    #[test]
    fn every_shell_is_fired_once_whatever_is_played() {
        let load = [4, 3, 1];
        for seed in 1..200_u32 {
            let mut gun = Gun::with(&load);
            let mut fired = [0; 3];
            let mut state = seed;
            // Fixture: xorshift32, a fixed play for every seed.
            let mut roll = |sides: u32| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state % sides
            };
            let mut rate = 1.0;
            while gun.supply.breech() != Breech::Empty {
                assert!(gun.now < 20_000, "seed {seed}: the gun is stuck");
                match roll(40) {
                    0..3 => gun.pick(roll(3) as u8),
                    3 => rate = [0.0, 0.4, 1.0][roll(3) as usize],
                    4..8 => {
                        if let Some(kind) = gun.supply.chambered() {
                            fired[usize::from(kind)] += 1;
                            gun.fire();
                        }
                    }
                    _ => {}
                }
                gun.tick(rate);
                let wire = postcard::to_allocvec(&gun.supply).unwrap();
                let read = postcard::from_bytes::<ShellSupply>(&wire)
                    .unwrap_or_else(|error| panic!("seed {seed}: {error}: {:?}", gun.supply));
                assert_eq!(read, gun.supply);
                for (lying, group) in gun.supply.lying().iter().zip(&gun.racks.groups) {
                    assert!(*lying <= group.places, "seed {seed}: {:?}", gun.supply);
                }
                let next = gun.supply.left()[usize::from(gun.supply.next())];
                assert!(next > 0 || gun.supply.breech() == Breech::Empty);
            }
            assert_eq!(fired, load, "seed {seed}");
        }
    }

    /// Shells lie in the fast group first, and a load takes as long as the group it comes from.
    #[test]
    fn the_ready_shells_go_first_and_then_loading_is_slower() {
        let mut gun = Gun::with(&[8]);
        assert_eq!(gun.supply.lying(), [3, 4]);
        let loads: Vec<_> = (0..7)
            .map(|_| {
                gun.fire();
                gun.ticks_to_load()
            })
            .collect();
        assert_eq!(loads, [20, 20, 20, 34, 34, 34, 34]);
        gun.fire();
        assert_eq!(gun.supply.breech(), Breech::Empty);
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
    /// turned round and back within a tick, a load ends on the tick it would have.
    #[test]
    fn a_load_turned_round_and_back_goes_on_from_where_it_is() {
        let speed = law().undo_speed.0 as u32;
        for (away, extra) in [(0, 0), (3, 3 + 3 * speed)] {
            let mut gun = Gun::with(&[3, 1]);
            gun.fire();
            for _ in 0..12 {
                gun.tick(1.0);
            }
            gun.pick(1);
            for _ in 0..away {
                gun.tick(1.0);
            }
            gun.pick(0);
            assert_eq!(gun.ticks_to_load(), 8 + extra - away, "{away} ticks undone");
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
        assert_eq!(gun.supply.lying(), [1, 4]);
        let rest = law().rest().raw();
        for _ in 0..rest + 30 {
            assert_eq!(gun.supply.lying(), [1, 4]);
            gun.tick(1.0);
        }
        assert_eq!(gun.supply.lying(), [2, 3], "one shell carried forward");
        for _ in 0..29 {
            gun.tick(1.0);
        }
        gun.fire();
        assert_eq!(gun.supply.lying(), [1, 3], "the second counts where it lay");
        gun.ticks_to_load();
        for _ in 0..rest + 2 * 30 {
            gun.tick(1.0);
        }
        assert_eq!(gun.supply.lying(), [3, 1]);
        let full = gun.supply.clone();
        for _ in 0..100 {
            gun.tick(1.0);
        }
        assert_eq!(gun.supply, full, "a full rack leaves nothing to do");
    }

    /// The pile the player reads: a shell leaves it when it is in the gun, not when it is fired
    /// after, and one taken out of the gun comes back when it lies there again.
    #[test]
    fn a_shell_on_its_way_in_still_counts_as_ready() {
        let mut gun = Gun::with(&[2, 1]);
        assert_eq!(gun.supply.ready(), 2);
        gun.fire();
        assert_eq!(gun.supply.ready(), 2);
        gun.ticks_to_load();
        assert_eq!(gun.supply.ready(), 1);
        gun.pick(1);
        gun.pick(1);
        assert_eq!(gun.supply.ready(), 1);
        for _ in 0..law().undone(TickSpan::of(20)).raw() {
            gun.tick(1.0);
        }
        assert_eq!(
            gun.supply.ready(),
            2,
            "back in its place, and the other in hand"
        );
    }

    /// The seconds beside the reticle are a promise the player times a shot by: whatever tick they
    /// are read on, a shell is in the gun when they have run out, a load undone first included.
    /// Fixture: a load from the ready places, and one from further back.
    #[test]
    fn a_shell_is_in_the_gun_when_the_seconds_shown_run_out() {
        for (shots, undone) in [(1, false), (1, true), (4, false), (4, true)] {
            let mut gun = Gun::with(&[5, 1]);
            for _ in 0..shots {
                gun.ticks_to_load();
                gun.fire();
            }
            for _ in 0..7 {
                gun.tick(1.0);
            }
            if undone {
                gun.pick(1);
            }
            let mut shown = Vec::new();
            while gun.supply.chambered().is_none() {
                let view = gun.supply.view(&gun.racks, at(gun.now), 1.0);
                let GunView::Loading {
                    secs: Some(secs), ..
                } = view.gun
                else {
                    panic!("a loader is at it: {view:?}");
                };
                shown.push((gun.now, secs));
                gun.tick(1.0);
            }
            assert!(shown.len() > 10);
            for (tick, secs) in shown {
                let left = TickSpan::of(gun.now - tick).secs();
                assert!(
                    (secs - left).abs() <= TickSpan::of(1).secs(),
                    "shot {shots}, undone {undone}: {secs} s shown {left} s before"
                );
            }
        }
    }

    /// Outside input: a supply whose shells do not add up, or that names a kind or a group it does
    /// not count, is refused where it is read, since the law indexes by them.
    #[test]
    fn a_supply_that_does_not_add_up_is_refused() {
        let sent = serde_json::to_value(ShellSupply::stowed(&racks(), &[4, 2])).unwrap();
        let read = |edit: fn(&mut serde_json::Value)| {
            let mut wire = sent.clone();
            edit(&mut wire);
            serde_json::from_value::<ShellSupply>(wire)
        };
        assert!(read(|_| {}).is_ok());
        assert!(read(|wire| wire["lying"][0] = 2.into()).is_err());
        assert!(read(|wire| wire["next"] = 2.into()).is_err());
        assert!(read(|wire| wire["breech"]["Loaded"]["shell"]["kind"] = 2.into()).is_err());
        assert!(read(|wire| wire["breech"]["Loaded"]["shell"]["from"] = 2.into()).is_err());
        for rate in [0.0, -0.5, 1.5, f32::NAN] {
            let wire = postcard::to_allocvec(&rate).unwrap();
            assert!(postcard::from_bytes::<LoadRate>(&wire).is_err(), "{rate}");
        }
    }
}
