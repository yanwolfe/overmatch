//! A clutch and a brake a side: a turn holds the pulled side's belt behind the other ([`Pulled`]).
//! Nothing ties the belts to the crank, so how far behind is the Driver's to choose, within its
//! [`TurnLimit`], and the tightest turn is about a belt at rest.

use super::*;

/// The admitted side clutches; the brakes they work with are the drivetrain's own.
#[derive(Clone, Debug)]
pub(crate) struct ClutchBrake {
    /// The belt force one closed clutch passes (N).
    clutch_capacity_n: f32,
    /// DERIVED distance between the belts' planes (m), twice the half-tread.
    gauge_m: f32,
}

impl ClutchBrake {
    pub(super) fn admit(clutch_capacity_n: f32, half_tread_m: f32) -> Result<Self, BevyError> {
        if !(clutch_capacity_n.is_finite() && clutch_capacity_n > 0.0) {
            return Err(refused(
                "ClutchBrake.clutch_capacity",
                "author a finite positive belt force per side (N)",
            ));
        }
        Ok(Self {
            clutch_capacity_n,
            gauge_m: 2.0 * half_tread_m,
        })
    }

    /// The most one side's clutch passes at the transmission's `condition` (N).
    pub(super) fn passes_n(&self, condition: f32) -> f32 {
        self.clutch_capacity_n * condition
    }

    pub(super) fn path(&self, pulled: Option<Pulled>) -> DrivePath {
        DrivePath::Sided {
            capacity_n: self.clutch_capacity_n,
            pulled,
        }
    }

    /// `steer` is the share of the hardest turn `limit` allows. The slowed belt leads the hull round
    /// to its own side driving forward and to the other in reverse, so a reverse gear pulls the
    /// opposite side: the key orders the yaw, alike in every tank.
    pub(super) fn order(&self, steer: f32, reverse: bool, limit: TurnLimit) -> SteerOrder {
        let side = if (steer > 0.0) != reverse {
            Side::Right
        } else {
            Side::Left
        };
        // How far behind the other belt, and what the pull on the other can spare.
        let most = match limit {
            TurnLimit::Grip {
                lateral_m_s2,
                speed_m_s,
                spare_n,
            } => {
                // A hull turning at `w` moves its belts `w·gauge` apart, and `w·v` is the limit's:
                // turning on the spot takes no lateral acceleration.
                let most_m_s = if speed_m_s > 0.0 {
                    lateral_m_s2 * self.gauge_m / speed_m_s
                } else {
                    f32::INFINITY
                };
                Some((most_m_s, spare_n[1 - side.index()]))
            }
            TurnLimit::Hardest => Some((f32::INFINITY, f32::INFINITY)),
            TurnLimit::Unfelt => None,
        };
        let pulled = most
            .filter(|_| steer.abs() >= dead())
            .map(|(most_m_s, spare_n)| Pulled {
                side,
                share: steer.abs().min(1.0),
                most_m_s,
                spare_n,
            });
        SteerOrder {
            path: self.path(pulled),
            power: pulled.map_or(TurnPower::None, |pulled| TurnPower::LowGear(pulled.share)),
        }
    }

    #[cfg(feature = "bitprobe")]
    pub(super) fn startup(&self, out: &mut crate::bitprobe::StartupBuilder) {
        out.f32(
            "transmission.steering.clutch_capacity_n",
            self.clutch_capacity_n,
        );
        out.f32("transmission.steering.gauge_m", self.gauge_m);
    }
}

/// The turn of a tank holding a belt `behind` the other ([`SteerState::ClutchBrake`]).
pub(super) fn turn(behind: f32) -> Turn {
    if behind == 0.0 {
        return Turn::Straight;
    }
    Turn::Held {
        side: if behind > 0.0 {
            Side::Right
        } else {
            Side::Left
        },
        metres_per_second: behind.abs(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::drive_fixture::side_clutch_drivetrain;

    fn levers(tp: &TransmissionParams) -> &ClutchBrake {
        let Steering::ClutchBrake(levers) = &tp.steering else {
            panic!("the fixture steers by side clutches")
        };
        levers
    }

    /// A moving turn asks the ground for no more than its limit: the held difference times the
    /// hull's speed never passes `limit · gauge`, and steer takes its share of it. The hull stays on
    /// its path relying on that; a bound dropped, fed the belt's speed in place of the hull's, or
    /// scaled by steer fails. Fixture: the outer belt a quarter faster than the hull.
    #[test]
    fn a_turn_holds_its_belt_no_further_behind_than_the_grip_allows() {
        let (_, tp) = side_clutch_drivetrain();
        let levers = levers(&tp);
        let lateral = 2.0; // Fixture limit, m/s².
        for speed in [0.5, 2.0, 8.0, 16.0] {
            let other = 1.25 * speed;
            let limit = TurnLimit::Grip {
                lateral_m_s2: lateral,
                speed_m_s: speed,
                spare_n: [f32::INFINITY; 2],
            };
            let behind = |steer: f32| {
                let pulled = levers.order(steer, false, limit).pulled();
                pulled.expect("a felt turn holds a belt").behind(other)
            };
            // The belt at rest is the tightest turn; past the speed it asks the limit at, the limit.
            let whole = other.min(lateral * levers.gauge_m / speed);
            // Resolution: two f32 roundings.
            let near = |a: f32, b: f32| (a - b).abs() <= 4.0 * f32::EPSILON * whole;
            assert!(near(behind(1.0), whole), "{} at {speed} m/s", behind(1.0));
            assert!(near(behind(0.5), 0.5 * whole));
            assert!(near(behind(-1.0), whole));
        }
    }

    /// The key against the motion asks for the hardest turn at any speed, a Driver who has felt
    /// nothing holds the tank straight, and a hull at rest turns about a belt at rest. A player
    /// brakes round a corner on the first; a limit kept there fails.
    #[test]
    fn the_hardest_turn_is_about_a_belt_at_rest() {
        let (_, tp) = side_clutch_drivetrain();
        let levers = levers(&tp);
        let at_rest = TurnLimit::Grip {
            lateral_m_s2: 0.0,
            speed_m_s: 0.0,
            spare_n: [f32::INFINITY; 2],
        };
        for limit in [TurnLimit::Hardest, at_rest] {
            let pulled = levers.order(1.0, false, limit).pulled();
            assert_eq!(pulled.expect("a turn holds a belt").behind(9.0), 9.0);
        }
        assert!(levers.order(1.0, false, TurnLimit::Unfelt).straight());
    }

    /// The foot and a turn work one brake a side: the held belt keeps the pedal whole and the other
    /// is let off by the share of its speed the turn holds, so a braking tank goes round, and one
    /// turning a little at speed keeps both brakes. A foot that presses both alike takes the turn
    /// out of a stop; one that lets off the held belt turns it the other way; one that lets off by
    /// the key's travel leaves a tank coasting round down a hill on one brake. Fixture: ground that
    /// lets the belts part by half their speed.
    #[test]
    fn a_turn_takes_the_share_it_holds_off_the_belt_it_goes_round_with() {
        let (_, tp) = side_clutch_drivetrain();
        let speed = 8.0;
        let bounded = TurnLimit::Grip {
            lateral_m_s2: 0.5 * speed * speed / levers(&tp).gauge_m,
            speed_m_s: speed,
            spare_n: [f32::INFINITY; 2],
        };
        for (steer, limit, other, expected) in [
            (0.0, TurnLimit::Hardest, speed, [0.8, 0.8]),
            (0.75, TurnLimit::Hardest, speed, [0.2, 0.8]),
            (-1.0, TurnLimit::Hardest, speed, [0.8, 0.0]),
            (1.0, bounded, speed, [0.4, 0.8]),
            (-0.5, bounded, speed, [0.8, 0.6]),
            (1.0, bounded, 0.0, [0.0, 0.8]),
        ] {
            let order = tp.steer_order(steer, false, limit);
            for (share, expected) in order.foot(0.8, [other; 2]).into_iter().zip(expected) {
                // Resolution: a few f32 roundings.
                assert!(
                    (share - expected).abs() <= 4.0 * f32::EPSILON,
                    "{steer} at {other} m/s: {share}, not {expected}"
                );
            }
        }
    }

    /// The Driver prices a turn by what the crank still carries: the outer belt's load whole, and
    /// of the held one's what its clutch drives, up to that clutch's capacity; its brake carries a
    /// belt the ground pushes on. A price that leaves out the turn holds a gear too tall for the
    /// outer belt; one that takes the held belt's push off it holds one too tall as well.
    #[test]
    fn the_crank_carries_the_outer_belt_and_what_the_held_ones_clutch_drives() {
        let (_, tp) = side_clutch_drivetrain();
        let capacity = levers(&tp).clutch_capacity_n;
        // Fixture: loads (N) along travel, one past a clutch's capacity and one within it.
        let (heavy, light) = (2.0 * capacity, 0.01 * capacity);
        for dir in [1.0, -1.0] {
            for held in Side::ALL {
                let price = |steer: f32, outer: f32, inner: f32| {
                    let steer = steer * dir * held.sign();
                    let priced = tp
                        .steer_order(steer, dir < 0.0, TurnLimit::Hardest)
                        .crank_load(
                            &tp,
                            tp.gears_fwd[0],
                            1.0,
                            dir,
                            outer + inner,
                            dir * held.sign() * (outer - inner),
                        );
                    priced.force_n
                };
                for (priced, load) in [
                    (price(0.0, light, heavy), light + heavy),
                    (price(1.0, heavy, light), heavy + light),
                    (price(1.0, light, heavy), light + capacity),
                    (price(1.0, light, -heavy), light),
                ] {
                    // Resolution: f32 sums of the fixture's loads.
                    assert!(
                        (priced - load).abs() <= 8.0 * f32::EPSILON * 2.0 * heavy,
                        "priced {priced} for {load} N"
                    );
                }
            }
        }
    }

    /// A gear is worth what the belts it drives put on the ground, each within its own grip and its
    /// clutch: both going straight, the outer one in a turn, and both again where the outer one cannot
    /// carry the load. The Driver relies on it to keep a gear its belts cannot use, and to climb in a
    /// turn on both clutches. Mutants: both belts' grip in any turn, one clutch wherever a side is
    /// pulled, and the grips pooled before the clutches bound them. Fixture: one belt gripping past a
    /// worn clutch and the other within it.
    #[test]
    fn a_gear_is_worth_what_the_belts_it_drives_put_down() {
        let (_, tp) = side_clutch_drivetrain();
        let condition = 0.5;
        let passes = condition * levers(&tp).clutch_capacity_n;
        let grip = [3.0 * passes, 0.25 * passes];
        let put = [passes, 0.25 * passes];
        let puts_down = |steer: f32, spare_n: f32| {
            let limit = TurnLimit::Grip {
                lateral_m_s2: 0.0,
                speed_m_s: 0.0,
                spare_n: [spare_n; 2],
            };
            tp.steer_order(steer, false, limit)
                .puts_down_n(grip, condition)
        };
        assert_eq!(puts_down(0.0, 1.0), put[0] + put[1], "straight");
        for held in Side::ALL {
            let steer = held.sign();
            assert_eq!(
                puts_down(steer, 1.0),
                put[1 - held.index()],
                "{held:?} held"
            );
            assert_eq!(puts_down(steer, -1.0), put[0] + put[1], "{held:?} sharing");
        }
    }

    /// A side clutch the law cannot work is refused before play, naming its field.
    #[test]
    fn an_unworkable_side_clutch_is_refused_by_field() {
        for capacity in [0.0, f32::NAN, f32::INFINITY] {
            let error = ClutchBrake::admit(capacity, 1.0)
                .expect_err("the clutch is unworkable")
                .to_string();
            assert!(
                error.contains("ClutchBrake.clutch_capacity") && error.contains("author"),
                "{error}"
            );
        }
    }
}
