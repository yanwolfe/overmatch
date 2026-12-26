//! How a tank steers (the game's tank driving model). [`SteeringSpec`] is the sheet's block, a
//! variant a mechanism, listing its own numbers alone; [`Steering`] is the admitted mechanism and
//! [`SteerState`] what it carries between ticks. The player's steer orders a turn, never a lever:
//! the mechanism makes that turn, within the Driver's [`TurnLimit`], a [`SteerOrder`] of the shared
//! hardware, and the drivetrain reads that order without asking who wrote it.
//!
//! A further mechanism is its own file beside [`geared`] and [`clutch_brake`], a variant of these
//! three enums with its arms here, and its data. The narrative is `transmission-design.md`,
//! "Steering mechanisms". Steer is a share of the turn in [-1, 1], positive to yaw the hull right
//! whichever way it drives; pairs are left then right.

use bevy::ecs::error::BevyError;

use super::{DriveMount, MEAN, SIDES, TransmissionParams, TransmissionState, dead};
use crate::provenance::{Provenance, Sourced};
use crate::track::side::Side;

mod clutch_brake;
mod geared;

use clutch_brake::ClutchBrake;
pub(super) use geared::Geared;
#[cfg(test)]
pub(crate) use geared::detents;

/// The sheet's steering block.
#[derive(serde::Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) enum SteeringSpec {
    /// The crank drives the belts' difference through gears of its own, one ratio a detent.
    Geared {
        /// Per forward gear `(R_tight, R_wide)` turn radii (m). The first pair sets each detent's
        /// crank ratio; every other row is checked against it.
        radii: Sourced<Vec<(f32, f32)>>,
        /// Per reverse gear, as `radii`.
        reverse_radii: Sourced<Vec<(f32, f32)>>,
        /// The force the steering gear puts on each belt before it slips (N); it drives one belt
        /// on and holds the other back, so their difference carries twice this.
        capacity: Sourced<f32>,
        /// The relative rounding a radius may carry against its detent's crank ratio.
        radius_rounding_share: Sourced<f32>,
        /// A gearbox with a brake of its own holds the belts' mean in a turn on the spot. `StandIn`
        /// names its missing torque and reduction: until they are sourced it carries what both side
        /// brakes do. A gearbox without that brake states `None`.
        #[serde(deserialize_with = "Option::deserialize")]
        neutral_hold: Option<Provenance>,
    },
    /// Each side has a clutch and a brake of its own, worked by one lever.
    ClutchBrake {
        /// The belt force a side's clutch passes before it slips (N).
        clutch_capacity: Sourced<f32>,
    },
}

/// The admitted mechanism.
#[derive(Clone, Debug)]
pub(super) enum Steering {
    Geared(Geared),
    ClutchBrake(ClutchBrake),
}

/// What a mechanism carries between ticks.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum SteerState {
    Geared {
        /// The engaged detent, none straight.
        detent: Option<Detent>,
        /// The gearbox brake's latch on the belts' mean; its handover to the side brakes waits for
        /// exact rest.
        neutral_hold: bool,
    },
    ClutchBrake {
        /// How far the pulled side's belt is held behind the other (m/s along travel), positive on
        /// the right; zero straight.
        behind: f32,
    },
}

/// A ratio of the steering gear.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Detent {
    Wide,
    Tight,
}

impl Detent {
    /// Its number on a readout.
    fn name(self) -> &'static str {
        match self {
            Self::Wide => "I",
            Self::Tight => "II",
        }
    }
}

/// The turn a tank makes, for a display.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize)]
pub enum Turn {
    Straight,
    /// The engaged detent's radius in the engaged gear.
    Radius {
        detent: Detent,
        metres: f32,
    },
    /// An engaged detent before the Driver has chosen the gear that gives it a radius.
    Ungeared {
        detent: Detent,
    },
    /// One side's belt held behind the other by `metres_per_second`.
    Held {
        side: Side,
        metres_per_second: f32,
    },
}

impl Turn {
    /// The turn as a readout's line, empty going straight.
    pub(crate) fn line(&self) -> String {
        match self {
            Self::Straight => String::new(),
            Self::Radius { detent, metres } => format!("STEER {} R~{metres:.0}m", detent.name()),
            Self::Ungeared { detent } => format!("STEER {}", detent.name()),
            Self::Held {
                side,
                metres_per_second,
            } => {
                let side = match side {
                    Side::Left => "L",
                    Side::Right => "R",
                };
                format!("STEER {side} {metres_per_second:.1} m/s behind")
            }
        }
    }

    /// The radius (m) the steering sets, where it sets one.
    #[cfg(test)]
    pub(crate) fn radius_m(&self) -> Option<f32> {
        match self {
            Self::Radius { metres, .. } => Some(*metres),
            Self::Straight | Self::Ungeared { .. } | Self::Held { .. } => None,
        }
    }
}

/// How hard the Driver lets a turn be, where the mechanism leaves that to the Driver. Steering gears
/// do not: their radius is the gear's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum TurnLimit {
    /// The hull, moving at `speed_m_s`, turns with no more than this lateral acceleration, its held
    /// belt's brake within `spare_n`.
    Grip {
        lateral_m_s2: f32,
        speed_m_s: f32,
        /// What each belt can still push once it alone carries the tank's whole load along travel (N,
        /// `[left, right]`), the most the other's brake may take: negative where it cannot carry the
        /// load, infinite where no travel key asks the tank on.
        spare_n: [f32; 2],
    },
    /// As hard as the mechanism turns.
    Hardest,
    /// The Driver has read nothing of the hull yet, as in a tank's first ticks, and holds it
    /// straight.
    Unfelt,
}

/// What steering asks of the shared hardware.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct SteerOrder {
    pub(super) path: DrivePath,
    pub(super) power: TurnPower,
}

/// What the turn asks of the engine when no pedal drives the tank: one that asks anything turns a
/// tank at rest.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum TurnPower {
    None,
    /// Fuel for this crank speed (rad/s): the crank turns the belts itself.
    Crank(f32),
    /// This share of the pedal in first gear, which drives one belt round the other.
    LowGear(f32),
}

/// How the gearbox reaches the belts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum DrivePath {
    /// One shaft drives the belts' mean, and a tie holds half their difference at `ratio` of the
    /// crank's speed (m/s per rad/s, zero straight) with up to `capacity_n` on each belt (N).
    Tied {
        ratio: f32,
        capacity_n: f32,
        /// The gearbox's own brake on the belts' mean (N of mean force), where it has one: latched
        /// ([`SteerState::holds_mean`]), it works in place of the side brakes. The tie arrests the
        /// belts' difference before that brake hands over.
        mean_stop_n: Option<f32>,
    },
    /// Each belt has its own clutch below the gearbox, passing up to `capacity_n` of belt force (N).
    /// Straight, both are closed; a turn works the `pulled` side's clutch and brake.
    Sided {
        capacity_n: f32,
        pulled: Option<Pulled>,
    },
}

/// The side a turn pulls. Its belt is held behind the other along travel: its brake slows it to that
/// speed and never drives it, and its clutch drives it up to that speed and never slows it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Pulled {
    pub(super) side: Side,
    /// The share of the hardest turn the limit allows, in (0, 1].
    share: f32,
    /// The belts' speed difference in that turn (m/s), short of the pulled belt's rest.
    most_m_s: f32,
    /// [`TurnLimit::Grip`]'s, of the other belt (N); where negative, its clutch gives what is missing.
    pub(super) spare_n: f32,
}

impl Pulled {
    /// The share of the other belt's speed, `other` along travel (m/s), that the belt is held behind
    /// it: all the turn asks for up to `most_m_s`, and round a belt at rest.
    fn held(&self, other: f32) -> f32 {
        if other > self.most_m_s {
            self.share * (self.most_m_s / other)
        } else {
            self.share
        }
    }

    /// How far (m/s) the belt is held behind the other, moving at `other` along travel. It is never
    /// asked to run backward, so a turn is tightest about a belt at rest.
    pub(super) fn behind(&self, other: f32) -> f32 {
        self.held(other) * other.max(0.0)
    }
}

/// What the crank carries of the ground's load in a turn (N), and how far that moves with the
/// load along travel and with the left belt's push beyond the right's.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct CrankLoad {
    pub(crate) force_n: f32,
    pub(crate) per_whole: f32,
    pub(crate) per_difference: f32,
}

impl SteerOrder {
    /// The pulled side, of a turn that holds a belt.
    pub(super) fn pulled(&self) -> Option<Pulled> {
        match self.path {
            DrivePath::Tied { .. } => None,
            DrivePath::Sided { pulled, .. } => pulled,
        }
    }

    /// The share of its capacity the Driver's `pedal` puts on each side brake, the belts at `along`
    /// travel (m/s). A turn lets off the belt it goes round with by the share of that belt's speed
    /// it holds the other behind: a braking tank goes round a belt at rest, and one that turns a
    /// little at speed keeps both brakes.
    pub(super) fn foot(&self, pedal: f32, along: [f32; 2]) -> [f32; 2] {
        let mut shares = [pedal; 2];
        if let Some(pulled) = self.pulled() {
            let outer = 1 - pulled.side.index();
            shares[outer] *= 1.0 - pulled.held(along[outer]);
        }
        shares
    }

    /// Nothing in the order turns the tank: no ratio between the belts and none of them held.
    pub(crate) fn straight(&self) -> bool {
        match self.path {
            DrivePath::Tied { ratio, .. } => ratio == 0.0,
            DrivePath::Sided { pulled, .. } => pulled.is_none(),
        }
    }

    /// How much each belt's speed counts in that of the gearbox's shaft, which the crank follows:
    /// both under a tie or side clutches both closed, and else the belt's that is not pulled.
    pub(crate) fn shaft(&self) -> [f64; 2] {
        self.pulled()
            .map_or(MEAN, |pulled| SIDES[1 - pulled.side.index()])
    }

    /// The speed of that shaft along `dir`, ±1 along the heading, at the belts' `speeds` (m/s).
    pub(crate) fn shaft_speed(&self, dir: f32, [left, right]: [f32; 2]) -> f32 {
        let [of_left, of_right] = self.shaft().map(|weight| weight as f32);
        dir * (of_left * left + of_right * right)
    }

    /// Half the belts' speed difference per rad/s of the crank, positive to the right; zero where
    /// nothing ties them.
    pub(crate) fn tie_ratio(&self) -> f32 {
        match self.path {
            DrivePath::Tied { ratio, .. } => ratio,
            DrivePath::Sided { .. } => 0.0,
        }
    }

    /// The belts' speed difference (m/s) at the crank speed the turn asks for.
    pub(super) fn tied_difference(&self) -> f32 {
        let ratio = self.tie_ratio().abs();
        if ratio == 0.0 {
            return 0.0;
        }
        let TurnPower::Crank(crank) = self.power else {
            panic!("a detent starts past the dead band (`geared::Detents::validate`)")
        };
        2.0 * ratio * crank
    }

    /// The most a gear puts on the ground (N) through the belts it drives, each no more than it grips
    /// (`grip`, N, `[left, right]`) and its clutch passes at the transmission's `condition`. A pulled
    /// belt counts only where the other cannot carry the load: elsewhere its clutch gives it what its
    /// hold lacks, not a gear's pull.
    pub(crate) fn puts_down_n(&self, grip: [f32; 2], condition: f32) -> f32 {
        match self.path {
            DrivePath::Tied { .. } => grip.iter().sum(),
            DrivePath::Sided { capacity_n, pulled } => Side::ALL
                .into_iter()
                .filter(|&side| {
                    pulled.is_none_or(|pulled| pulled.side != side || pulled.spare_n < 0.0)
                })
                .map(|side| grip[side.index()].min(capacity_n * condition))
                .sum(),
        }
    }

    /// The crank's share of the load `whole` along travel `dir`, with the belts' push `difference`
    /// (left less right, along the heading), through a gear of reduction `gear`; `condition` is
    /// the transmission's.
    pub(crate) fn crank_load(
        &self,
        tp: &TransmissionParams,
        gear: f32,
        condition: f32,
        dir: f32,
        whole: f32,
        difference: f32,
    ) -> CrankLoad {
        let (per_whole, per_difference, passed) = match self.path {
            // The tie turns the belts' difference with the crank, so it carries their push too.
            DrivePath::Tied { ratio, .. } => (1.0, ratio * gear / tp.sprocket_radius, 0.0),
            DrivePath::Sided { capacity_n, pulled } => pulled
                .and_then(|pulled| {
                    let outer = 0.5 * dir * pulled.side.sign();
                    let inner = 0.5 * whole - outer * difference;
                    let passed = inner.clamp(0.0, capacity_n * condition);
                    // The outer belt's load whole, and of the inner's what its clutch drives: its
                    // brake carries a belt the ground pushes on.
                    (inner != passed).then_some((0.5, outer, passed))
                })
                .unwrap_or((1.0, 0.0, 0.0)),
        };
        CrankLoad {
            force_n: per_whole * whole + per_difference * difference + passed,
            per_whole,
            per_difference,
        }
    }

    pub(super) fn mean_stop_n(&self) -> Option<f32> {
        match self.path {
            DrivePath::Tied { mean_stop_n, .. } => mean_stop_n,
            DrivePath::Sided { .. } => None,
        }
    }
}

/// The hardware a mechanism is admitted on.
pub(super) struct Fitting<'a> {
    pub(super) mount: DriveMount,
    pub(super) gears_fwd: &'a [f32],
    pub(super) gears_rev: &'a [f32],
    /// A side brake's sliding capacity (N) and its static multiplier.
    pub(super) brake_capacity_n: f32,
    pub(super) brake_static_factor: f32,
}

/// A refusal of the steering block's `field`, saying what to author.
fn refused(field: &str, fix: impl std::fmt::Display) -> BevyError {
    super::refused(format_args!("steering.{field}"), fix)
}

impl Steering {
    pub(super) fn admit(spec: &SteeringSpec, on: &Fitting) -> Result<Self, BevyError> {
        match spec {
            SteeringSpec::Geared {
                radii,
                reverse_radii,
                capacity,
                radius_rounding_share,
                neutral_hold,
            } => Geared::admit(
                [&radii.0, &reverse_radii.0],
                capacity.0,
                radius_rounding_share.0,
                neutral_hold.as_ref(),
                on,
            )
            .map(Self::Geared),
            SteeringSpec::ClutchBrake { clutch_capacity } => {
                ClutchBrake::admit(clutch_capacity.0, on.mount.half_tread_m).map(Self::ClutchBrake)
            }
        }
    }

    /// The state of a tank whose steering has not been touched.
    pub(super) fn untouched(&self) -> SteerState {
        match self {
            Self::Geared(_) => SteerState::Geared {
                detent: None,
                neutral_hold: false,
            },
            Self::ClutchBrake(_) => SteerState::ClutchBrake { behind: 0.0 },
        }
    }

    /// `state` is one of this mechanism's own.
    pub(super) fn holds(&self, state: SteerState) -> bool {
        matches!(
            (self, state),
            (Self::Geared(_), SteerState::Geared { .. })
                | (Self::ClutchBrake(_), SteerState::ClutchBrake { .. })
        )
    }

    /// Every path the mechanism can order, whole, for the load gate's conditioning check.
    pub(super) fn paths(&self) -> Vec<DrivePath> {
        match self {
            Self::Geared(gear) => gear.paths(),
            Self::ClutchBrake(levers) => vec![levers.path(None)],
        }
    }

    /// Latch the brake on the belts' mean, where the mechanism has one.
    pub(super) fn latch_mean(&self, state: &mut SteerState) {
        match (self, state) {
            (Self::Geared(gear), SteerState::Geared { neutral_hold, .. }) => {
                *neutral_hold = gear.neutral_hold_n.is_some();
            }
            (Self::ClutchBrake(_), SteerState::ClutchBrake { .. }) => {} // It holds no mean.
            (_, state) => self.mismatched(*state),
        }
    }

    fn mismatched(&self, state: SteerState) -> ! {
        panic!(
            "a tank's steering state is built from its own mechanism, never {state:?} beside {self:?}"
        )
    }

    /// The most one side's clutch passes its belt at the transmission's `condition` (N). Steering gears
    /// have no such clutch, and none bounds their turn.
    pub(super) fn side_passes_n(&self, condition: f32) -> f32 {
        match self {
            Self::Geared(_) => f32::INFINITY,
            Self::ClutchBrake(levers) => levers.passes_n(condition),
        }
    }
}

impl TransmissionParams {
    #[cfg(feature = "bitprobe")]
    pub(crate) fn steering_startup(&self, out: &mut crate::bitprobe::StartupBuilder) {
        match &self.steering {
            Steering::Geared(gear) => gear.startup(out),
            Steering::ClutchBrake(levers) => levers.startup(out),
        }
    }

    /// The order `steer` gives, within `limit`, a tank on the `reverse` ladder or the forward.
    pub(crate) fn steer_order(&self, steer: f32, reverse: bool, limit: TurnLimit) -> SteerOrder {
        match &self.steering {
            Steering::Geared(gear) => gear.order(self, steer),
            Steering::ClutchBrake(levers) => levers.order(steer, reverse, limit),
        }
    }

    /// The turn `st` makes in its engaged gear, or by its steering alone before one is chosen.
    pub(crate) fn turn(&self, st: &TransmissionState) -> Turn {
        match (&self.steering, st.steer) {
            (Steering::Geared(gear), SteerState::Geared { detent, .. }) => match detent {
                None => Turn::Straight,
                Some(detent) if st.launch == super::LaunchState::Unchosen => {
                    Turn::Ungeared { detent }
                }
                Some(detent) => Turn::Radius {
                    detent,
                    metres: gear.radius_m(detent, st.reverse, st.gear),
                },
            },
            (Steering::ClutchBrake(_), SteerState::ClutchBrake { behind }) => {
                clutch_brake::turn(behind)
            }
            (steering, state) => steering.mismatched(state),
        }
    }
}

impl SteerState {
    /// Move the mechanism to `steer`, whose order is `order`, with the belts at `along` travel
    /// (m/s).
    pub(super) fn follow(&mut self, steer: f32, order: &SteerOrder, along: [f32; 2]) {
        match self {
            Self::Geared { detent, .. } => *detent = geared::detent(steer),
            Self::ClutchBrake { behind } => {
                *behind = order.pulled().map_or(0.0, |pulled| {
                    pulled.side.sign() * pulled.behind(along[1 - pulled.side.index()])
                });
            }
        }
    }

    /// A brake of the mechanism's own holds the belts' mean.
    pub(crate) fn holds_mean(&self) -> bool {
        match self {
            Self::Geared { neutral_hold, .. } => *neutral_hold,
            Self::ClutchBrake { .. } => false,
        }
    }

    pub(super) fn release_mean(&mut self) {
        match self {
            Self::Geared { neutral_hold, .. } => *neutral_hold = false,
            Self::ClutchBrake { .. } => {} // It holds no mean.
        }
    }

    /// The canonical words: detent (0 straight, 1 wide, 2 tight), how far a belt is held behind (m/s),
    /// and the brake on the mean. A tank keeps its mechanism, so a word the mechanism lacks reads zero throughout.
    pub(super) fn words(self) -> (u8, f32, bool) {
        match self {
            Self::Geared {
                detent,
                neutral_hold,
            } => (
                match detent {
                    None => 0,
                    Some(Detent::Wide) => 1,
                    Some(Detent::Tight) => 2,
                },
                0.0,
                neutral_hold,
            ),
            Self::ClutchBrake { behind } => (0, behind, false),
        }
    }
}
