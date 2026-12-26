//! A clutch and a brake a side, worked by one lever: over its first travel the pulled side's
//! clutch lets go, over the rest its brake comes on. Nothing ties the belts to the crank, so the
//! tank turns only as far as the pulled belt is slowed, and never on the spot.

use super::*;

/// The admitted side clutches; the brakes they work with are the drivetrain's own.
#[derive(Clone, Debug)]
pub(crate) struct ClutchBrake {
    /// The belt force one closed clutch passes (N).
    clutch_capacity_n: f32,
    /// Lever travel that frees the clutch, where the brake begins.
    clutch_free_at: f32,
}

/// The lever travel, positive on the right, that yaws the hull as `steer` asks. The slowed belt
/// leads the hull round to its own side driving forward and to the other in reverse, so an engaged
/// reverse gear takes the opposite lever. A feel choice: the key orders the yaw, alike in every
/// tank; the owner judges it by driving.
pub(super) fn lever(steer: f32, reverse: bool) -> f32 {
    let travel = steer.clamp(-1.0, 1.0);
    if reverse { -travel } else { travel }
}

impl ClutchBrake {
    pub(super) fn admit(clutch_capacity_n: f32, clutch_free_at: f32) -> Result<Self, BevyError> {
        if !(clutch_capacity_n.is_finite() && clutch_capacity_n > 0.0) {
            return Err(refused(
                "ClutchBrake.clutch_capacity",
                "author a finite positive belt force per side (N)",
            ));
        }
        if !(clutch_free_at > dead() && clutch_free_at < 1.0) {
            return Err(refused(
                "ClutchBrake.clutch_free_at",
                format_args!(
                    "author a share of lever travel between the {} dead band and 1, so the clutch \
                     and the brake each have travel",
                    dead()
                ),
            ));
        }
        Ok(Self {
            clutch_capacity_n,
            clutch_free_at,
        })
    }

    /// The pulled side, the share of its clutch still closed and the share of its brake applied.
    fn pull(&self, lever: f32) -> (Side, f32, f32) {
        let share = |from: f32, to: f32| ((lever.abs() - from) / (to - from)).clamp(0.0, 1.0);
        (
            if lever > 0.0 { Side::Right } else { Side::Left },
            1.0 - share(dead(), self.clutch_free_at),
            share(self.clutch_free_at, 1.0),
        )
    }

    pub(super) fn order(&self, lever: f32) -> SteerOrder {
        let (side, closed, applied) = self.pull(lever);
        let (mut clutch, mut brake) = ([1.0; 2], [0.0; 2]);
        clutch[side.index()] = closed;
        brake[side.index()] = applied;
        SteerOrder {
            path: DrivePath::Sided {
                capacity_n: self.clutch_capacity_n,
                clutch,
            },
            brake,
            power: TurnPower::None,
        }
    }

    pub(super) fn turn(&self, lever: f32) -> Turn {
        let (side, clutch, brake) = self.pull(lever);
        if (clutch, brake) == (1.0, 0.0) {
            return Turn::Straight;
        }
        Turn::Lever {
            side,
            clutch,
            brake,
        }
    }

    #[cfg(feature = "bitprobe")]
    pub(super) fn startup(&self, out: &mut crate::bitprobe::StartupBuilder) {
        out.f32(
            "transmission.steering.clutch_capacity_n",
            self.clutch_capacity_n,
        );
        out.f32("transmission.steering.clutch_free_at", self.clutch_free_at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::drive_fixture::side_clutch_drivetrain;

    /// The lever law: travel first lets the pulled side's clutch go whole, then brings its brake on
    /// whole, and never touches the other side. A gentle turn relies on the first travel braking
    /// nothing; a lever working both at once, or the outer side, fails.
    #[test]
    fn a_lever_frees_its_clutch_and_then_brakes_its_own_side() {
        // Fixture: a clutch free at two fifths of the travel.
        let levers = ClutchBrake::admit(1.0, 0.4).expect("a fixture pair of levers");
        for (pulled, held) in [(Side::Left, Side::Right), (Side::Right, Side::Left)] {
            let at = |travel: f32| {
                let SteerOrder {
                    path: DrivePath::Sided { clutch, .. },
                    brake,
                    power: TurnPower::None,
                } = levers.order(pulled.sign() * travel)
                else {
                    panic!("levers order side clutches and no crank speed")
                };
                assert_eq!((clutch[held.index()], brake[held.index()]), (1.0, 0.0));
                (clutch[pulled.index()], brake[pulled.index()])
            };
            assert_eq!(at(dead()), (1.0, 0.0), "the dead band pulls nothing");
            assert_eq!(at(0.4), (0.0, 0.0), "free, and not yet braked");
            assert_eq!(at(1.0), (0.0, 1.0));
            let mut last = at(0.0);
            for travel in 1..=100 {
                let (clutch, brake) = at(travel as f32 / 100.0);
                assert!(
                    clutch <= last.0 && brake >= last.1,
                    "more lever never lets up"
                );
                assert!(
                    clutch == 0.0 || brake == 0.0,
                    "the brake waits for the clutch"
                );
                last = (clutch, brake);
            }
        }
    }

    /// The Driver prices a turn by what the crank still carries: the outer belt's load whole, and
    /// of the inner's no more than its slipping clutch passes. A price that leaves out the turn
    /// holds a gear too tall for the outer belt; one that keeps the whole load drops a gear for a
    /// belt the engine no longer drives.
    #[test]
    fn the_crank_carries_the_outer_belt_and_what_the_inner_clutch_passes() {
        let (_, tp) = side_clutch_drivetrain();
        let Steering::ClutchBrake(levers) = &tp.steering else {
            panic!("the fixture steers by levers")
        };
        // Fixture: loads (N) along travel on a belt a part-closed clutch cannot carry, and on one
        // it can.
        let (heavy, light) = (levers.clutch_capacity_n, 0.01 * levers.clutch_capacity_n);
        let quarter = 0.5 * levers.clutch_free_at;
        for dir in [1.0, -1.0] {
            for pulled in Side::ALL {
                let price = |travel: f32, outer: f32, inner: f32| {
                    levers.order(pulled.sign() * travel).crank_load(
                        &tp,
                        tp.gears_fwd[0],
                        1.0,
                        dir,
                        outer + inner,
                        dir * pulled.sign() * (outer - inner),
                    )
                };
                let near = |priced: CrankLoad, load: f32| {
                    // Resolution: f32 sums of the fixture's loads.
                    assert!(
                        (priced.force_n - load).abs() <= 8.0 * f32::EPSILON * 2.0 * heavy,
                        "priced {priced:?} for {load} N"
                    );
                };
                near(price(0.0, light, heavy), light + heavy);
                near(price(levers.clutch_free_at, light, heavy), light);
                near(price(1.0, heavy, light), heavy);
                near(price(quarter, heavy, light), heavy + light);
                let (_, closed, _) = levers.pull(quarter);
                near(price(quarter, light, heavy), light + closed * heavy);
            }
        }
    }

    /// A lever pair the law cannot work is refused before play, naming its field.
    #[test]
    fn unworkable_levers_are_refused_by_field() {
        for (capacity, free_at, field) in [
            (0.0, 0.5, "ClutchBrake.clutch_capacity"),
            (f32::NAN, 0.5, "ClutchBrake.clutch_capacity"),
            (f32::INFINITY, 0.5, "ClutchBrake.clutch_capacity"),
            (1.0, dead(), "ClutchBrake.clutch_free_at"),
            (1.0, 1.0, "ClutchBrake.clutch_free_at"),
            (1.0, f32::NAN, "ClutchBrake.clutch_free_at"),
        ] {
            let error = ClutchBrake::admit(capacity, free_at)
                .expect_err("the levers are unworkable")
                .to_string();
            assert!(error.contains(field) && error.contains("author"), "{error}");
        }
    }
}
