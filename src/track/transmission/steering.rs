//! How a tank steers (the game's tank driving model). [`SteeringSpec`] is the sheet's block, a
//! variant a mechanism, listing its own numbers alone; [`Steering`] is the admitted mechanism and
//! [`SteerState`] what it carries between ticks. The mechanism turns the steering pedal's travel
//! into a [`SteerOrder`] of the shared hardware, and the drivetrain reads that order without
//! asking who wrote it.
//!
//! A further mechanism is its own file beside [`geared`] and [`clutch_brake`], a variant of these
//! three enums with its arms here, and its data. The narrative is `transmission-design.md`,
//! "Steering mechanisms". Steer is travel in [-1, 1], positive to yaw the hull right whichever way
//! it drives; pairs are left then right.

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
    /// Each side has a clutch and a brake of its own, worked by one lever: the T-34-85's (#468).
    ClutchBrake {
        /// The belt force a side's clutch passes before it slips (N).
        clutch_capacity: Sourced<f32>,
        /// The share of lever travel at which the clutch is free and the brake begins.
        clutch_free_at: Sourced<f32>,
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
        /// The travel of the lever really pulled, positive on the right.
        lever: f32,
    },
}

/// A ratio of the steering gear.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Detent {
    Wide,
    Tight,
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
    /// A pulled side: the shares of its clutch still closed and of its brake applied.
    Lever {
        side: Side,
        clutch: f32,
        brake: f32,
    },
}

impl Turn {
    /// The turn as a readout's line, empty going straight.
    pub(crate) fn line(&self) -> String {
        match self {
            Self::Straight => String::new(),
            Self::Radius { detent, metres } => {
                let detent = match detent {
                    Detent::Wide => "I",
                    Detent::Tight => "II",
                };
                format!("STEER {detent} R~{metres:.0}m")
            }
            Self::Lever {
                side,
                clutch,
                brake,
            } => {
                let side = match side {
                    Side::Left => "L",
                    Side::Right => "R",
                };
                format!(
                    "LEVER {side} clutch {:.0}% brake {:.0}%",
                    100.0 * clutch,
                    100.0 * brake
                )
            }
        }
    }

    /// The radius (m) the steering sets, where it sets one.
    #[cfg(test)]
    pub(crate) fn radius_m(&self) -> Option<f32> {
        match self {
            Self::Radius { metres, .. } => Some(*metres),
            Self::Straight | Self::Lever { .. } => None,
        }
    }
}

/// What steering asks of the shared hardware.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct SteerOrder {
    pub(super) path: DrivePath,
    /// The share of each side brake's capacity.
    pub(super) brake: [f32; 2],
    pub(super) power: TurnPower,
}

/// What the turn asks of the engine when no pedal drives the tank: one that asks anything turns a
/// tank at rest.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum TurnPower {
    None,
    /// Fuel for this crank speed (rad/s): the crank turns the belts itself.
    Crank(f32),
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
    /// Each belt has its own clutch below the gearbox, passing up to `capacity_n` of belt force
    /// (N), of which the order leaves each side the share in `clutch`.
    Sided { capacity_n: f32, clutch: [f32; 2] },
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
    /// The same order with its turn dropped.
    pub(super) fn straightened(self) -> Self {
        Self {
            path: match self.path {
                DrivePath::Tied {
                    capacity_n,
                    mean_stop_n,
                    ..
                } => DrivePath::Tied {
                    ratio: 0.0,
                    capacity_n,
                    mean_stop_n,
                },
                DrivePath::Sided { capacity_n, .. } => DrivePath::Sided {
                    capacity_n,
                    clutch: [1.0; 2],
                },
            },
            brake: [0.0; 2],
            power: TurnPower::None,
        }
    }

    /// The share of each side brake in use under the Driver's `pedal`: the foot and the turn work
    /// one device.
    pub(super) fn foot(&self, pedal: f32) -> [f32; 2] {
        self.brake.map(|steering| pedal.max(steering))
    }

    /// Nothing in the order turns the tank: no ratio between the belts, no clutch let go and no
    /// brake.
    pub(crate) fn straight(&self) -> bool {
        let even = match self.path {
            DrivePath::Tied { ratio, .. } => ratio == 0.0,
            DrivePath::Sided { clutch, .. } => clutch == [1.0; 2],
        };
        even && self.brake == [0.0; 2]
    }

    /// How much each belt's speed counts in that of the gearbox's shaft, which the crank follows:
    /// both under a tie, and the closed side's alone once the other's clutch lets go.
    pub(crate) fn shaft(&self) -> [f64; 2] {
        match self.path {
            DrivePath::Tied { .. } => MEAN,
            DrivePath::Sided { clutch, .. } => Side::ALL
                .into_iter()
                .find(|pulled| clutch[pulled.index()] < 1.0)
                .map_or(MEAN, |pulled| SIDES[1 - pulled.index()]),
        }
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

    /// The most belt force (N) the clutches below the gearbox pass at the transmission's
    /// `condition`; the main clutch alone bounds a tied path.
    pub(crate) fn passes_n(&self, condition: f32) -> f32 {
        match self.path {
            DrivePath::Tied { .. } => f32::INFINITY,
            DrivePath::Sided { capacity_n, clutch } => {
                (clutch[0] + clutch[1]) * capacity_n * condition
            }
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
            DrivePath::Sided { capacity_n, clutch } => {
                let slipping = Side::ALL.into_iter().find_map(|pulled| {
                    let passes = clutch[pulled.index()] * capacity_n * condition;
                    let outer = 0.5 * dir * pulled.sign();
                    let inner = 0.5 * whole - outer * difference;
                    (clutch[pulled.index()] < 1.0 && inner.abs() > passes)
                        .then_some((outer, passes.copysign(inner)))
                });
                // The outer belt's load whole, and of the inner's what its clutch passes.
                slipping.map_or((1.0, 0.0, 0.0), |(outer, passes)| (0.5, outer, passes))
            }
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
            SteeringSpec::ClutchBrake {
                clutch_capacity,
                clutch_free_at,
            } => ClutchBrake::admit(clutch_capacity.0, clutch_free_at.0).map(Self::ClutchBrake),
        }
    }

    /// The state of a tank whose steering has not been touched.
    pub(super) fn untouched(&self) -> SteerState {
        match self {
            Self::Geared(_) => SteerState::Geared {
                detent: None,
                neutral_hold: false,
            },
            Self::ClutchBrake(_) => SteerState::ClutchBrake { lever: 0.0 },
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
            Self::ClutchBrake(levers) => vec![levers.order(0.0).path],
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
}

impl TransmissionParams {
    #[cfg(feature = "bitprobe")]
    pub(crate) fn steering_startup(&self, out: &mut crate::bitprobe::StartupBuilder) {
        match &self.steering {
            Steering::Geared(gear) => gear.startup(out),
            Steering::ClutchBrake(levers) => levers.startup(out),
        }
    }

    /// The order the pedal's travel `steer` gives a tank on the `reverse` ladder or the forward.
    pub(crate) fn steer_order(&self, steer: f32, reverse: bool) -> SteerOrder {
        match &self.steering {
            Steering::Geared(gear) => gear.order(self, steer),
            Steering::ClutchBrake(levers) => levers.order(clutch_brake::lever(steer, reverse)),
        }
    }

    /// The turn `st` makes in its engaged gear.
    pub(crate) fn turn(&self, st: &TransmissionState) -> Turn {
        match (&self.steering, st.steer) {
            (Steering::Geared(gear), SteerState::Geared { detent, .. }) => {
                detent.map_or(Turn::Straight, |detent| Turn::Radius {
                    detent,
                    metres: gear.radius_m(detent, st.reverse, st.gear),
                })
            }
            (Steering::ClutchBrake(levers), SteerState::ClutchBrake { lever }) => {
                levers.turn(lever)
            }
            (steering, state) => steering.mismatched(state),
        }
    }
}

impl SteerState {
    /// Move the mechanism to the pedal's travel `steer`, on the `reverse` ladder or the forward.
    pub(super) fn follow(&mut self, steer: f32, reverse: bool) {
        match self {
            Self::Geared { detent, .. } => *detent = geared::detent(steer),
            Self::ClutchBrake { lever } => *lever = clutch_brake::lever(steer, reverse),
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

    /// The canonical words: detent (0 straight, 1 wide, 2 tight), lever travel, and the brake on
    /// the mean. A tank keeps its mechanism, so a word the mechanism lacks reads zero throughout.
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
            Self::ClutchBrake { lever } => (0, lever, false),
        }
    }
}
