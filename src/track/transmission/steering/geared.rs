//! Steering gears (the L600 family): the main clutch drives the belts' mean, and the crank drives
//! their difference through one ratio a detent. A radius is the tie's ratio over the engaged
//! gear's, so it holds at any belt speed, and an open or idle gearbox leaves a turn on the spot.

use super::*;

/// The admitted steering gear.
#[derive(Clone, Debug)]
pub(crate) struct Geared {
    /// DERIVED half the belts' difference per rad/s of the crank, `(tight, wide)`.
    pub(crate) crank_ratio: (f32, f32),
    /// The authored `(R_tight, R_wide)` rows (m), forward then reverse: a display reads them.
    radii_m: [Vec<(f32, f32)>; 2],
    /// Force capacity on each belt (N).
    pub(crate) capacity_n: f32,
    /// The gearbox brake on the belts' mean (N of mean force), where the gearbox has one.
    pub(crate) neutral_hold_n: Option<f32>,
}

/// The detent a pedal's travel selects, none straight.
pub(super) fn detent(steer: f32) -> Option<Detent> {
    let travel = steer.abs();
    let feel = crate::track::drive::drive_feel();
    if travel >= feel.tight_on.0 {
        Some(Detent::Tight)
    } else {
        (travel >= feel.wide_on.0).then_some(Detent::Wide)
    }
}

impl Geared {
    /// `radii` are the forward and the reverse table.
    pub(super) fn admit(
        radii: [&[(f32, f32)]; 2],
        capacity_n: f32,
        rounding: f32,
        neutral_hold: Option<&Provenance>,
        on: &Fitting,
    ) -> Result<Self, BevyError> {
        let ladders = [
            ("Geared.radii", on.gears_fwd, radii[0]),
            ("Geared.reverse_radii", on.gears_rev, radii[1]),
        ];
        for (field, gears, rows) in ladders {
            if rows.len() != gears.len() {
                return Err(refused(
                    field,
                    format_args!(
                        "{} rows for {} gears; author one (tight, wide) pair per gear of its ladder",
                        rows.len(),
                        gears.len()
                    ),
                ));
            }
            if !rows
                .iter()
                .all(|&(tight, wide)| wide.is_finite() && 0.0 < tight && tight <= wide)
            {
                return Err(refused(
                    field,
                    "author finite positive radii (m), each row's tight one no wider than its wide",
                ));
            }
        }
        if !(capacity_n > 0.0 && (2.0 * capacity_n).is_finite()) {
            return Err(refused(
                "Geared.capacity",
                "author a finite positive force per belt (N)",
            ));
        }
        if !(0.0..1.0).contains(&rounding) {
            return Err(refused(
                "Geared.radius_rounding_share",
                "author a rounding bound in [0, 1)",
            ));
        }
        let DriveMount {
            sprocket_radius_m,
            half_tread_m,
            ..
        } = on.mount;
        let scale = half_tread_m * sprocket_radius_m / on.gears_fwd[0];
        let (tight, wide) = radii[0][0];
        let crank_ratio = (scale / tight, scale / wide);
        for (field, gears, rows) in ladders {
            for (row, (gear, &(tight, wide))) in gears.iter().zip(rows).enumerate() {
                for (detent, radius, ratio) in [
                    ("tight", tight, crank_ratio.0),
                    ("wide", wide, crank_ratio.1),
                ] {
                    let curvature = ratio * gear / sprocket_radius_m;
                    if ![ratio, curvature, ratio * capacity_n]
                        .iter()
                        .all(|v| v.is_finite() && *v > 0.0)
                        || !(1.0 + curvature * curvature).is_finite()
                    {
                        return Err(refused(
                            field,
                            format_args!(
                                "row {row} {detent}: non-finite or nonpositive derived steering \
                                 curvature; correct the radii, gearbox speeds, sprocket radius or \
                                 half-tread"
                            ),
                        ));
                    }
                    let predicted = half_tread_m * sprocket_radius_m / (gear * ratio);
                    if !predicted.is_finite() || (predicted - radius).abs() > radius * rounding {
                        return Err(refused(
                            field,
                            format_args!(
                                "row {row} {detent}: {radius} m is past radius_rounding_share \
                                 {rounding} of the {predicted} m its detent's one crank ratio \
                                 makes; author radii consistent with the first forward row"
                            ),
                        ));
                    }
                }
            }
        }
        let neutral_hold_n = match neutral_hold {
            None => None,
            Some(Provenance::StandIn(note)) if !note.trim().is_empty() => {
                Some(2.0 * on.brake_capacity_n)
            }
            Some(_) => {
                return Err(refused(
                    "Geared.neutral_hold",
                    "author StandIn naming the missing gearbox-brake torque and reduction, or None \
                     for a gearbox without that brake",
                ));
            }
        };
        if neutral_hold_n.is_some_and(|hold| !(hold * on.brake_static_factor).is_finite()) {
            return Err(refused(
                "Geared.neutral_hold",
                "the side brakes' capacity it carries is past f32; correct brakes.rating",
            ));
        }
        Ok(Self {
            crank_ratio,
            radii_m: radii.map(<[_]>::to_vec),
            capacity_n,
            neutral_hold_n,
        })
    }

    fn path(&self, ratio: f32, neutral_hold: bool) -> DrivePath {
        DrivePath::Tied {
            ratio,
            capacity_n: self.capacity_n,
            mean_stop_n: neutral_hold.then(|| {
                self.neutral_hold_n
                    .expect("only a gearbox with a brake of its own latches it")
            }),
        }
    }

    pub(super) fn paths(&self) -> Vec<DrivePath> {
        [0.0, self.crank_ratio.0, self.crank_ratio.1]
            .map(|ratio| self.path(ratio, false))
            .to_vec()
    }

    /// The tie follows the steer's own sign in either travel direction: the steering shaft is
    /// independent of the gearbox.
    pub(super) fn order(
        &self,
        tp: &TransmissionParams,
        steer: f32,
        neutral_hold: bool,
    ) -> SteerOrder {
        let ratio = match detent(steer) {
            None => 0.0,
            Some(Detent::Wide) => self.crank_ratio.1,
            Some(Detent::Tight) => self.crank_ratio.0,
        };
        let travel = steer.abs();
        SteerOrder {
            path: self.path(steer.signum() * ratio, neutral_hold),
            brake: [0.0; 2],
            crank: (travel >= dead()).then(|| tp.launch_omega(travel.min(1.0))),
        }
    }

    /// The radius of `detent` in `gear` of the engaged ladder (m): equal gear numbers of two
    /// ladders are different gears.
    pub(super) fn radius_m(&self, detent: Detent, reverse: bool, gear: u8) -> f32 {
        let (tight, wide) = *self.radii_m[usize::from(reverse)]
            .get(usize::from(gear) - 1)
            .expect("an engaged gear has an admitted steering row on its own ladder");
        match detent {
            Detent::Wide => wide,
            Detent::Tight => tight,
        }
    }

    #[cfg(feature = "bitprobe")]
    pub(super) fn startup(&self, out: &mut crate::bitprobe::StartupBuilder) {
        out.f32(
            "transmission.steering.crank_ratio.tight",
            self.crank_ratio.0,
        );
        out.f32("transmission.steering.crank_ratio.wide", self.crank_ratio.1);
        out.f32("transmission.steering.capacity_n", self.capacity_n);
        if let Some(rating) = self.neutral_hold_n {
            out.f32("transmission.steering.neutral_hold_n", rating);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::drive_fixture::{
        compact_drivetrain, fresh, lab_drivetrain, tiger_drivetrain,
    };

    /// One pedal travel selects one detent whatever was engaged: entry and release share a
    /// threshold. A retained exit band fails just below either one.
    #[test]
    fn a_detent_uses_one_threshold_from_every_history() {
        let feel = crate::track::drive::drive_feel();
        let (wide, tight) = (feel.wide_on.0, feel.tight_on.0);
        for prior in [None, Some(Detent::Wide), Some(Detent::Tight)] {
            for (travel, expected) in [
                (0.0, None),
                (wide.next_down(), None),
                (wide, Some(Detent::Wide)),
                (tight.next_down(), Some(Detent::Wide)),
                (tight, Some(Detent::Tight)),
                (1.0, Some(Detent::Tight)),
            ] {
                for steer in [travel, -travel] {
                    let mut state = SteerState::Geared {
                        detent: prior,
                        neutral_hold: false,
                    };
                    state.follow(steer);
                    let SteerState::Geared { detent, .. } = state else {
                        panic!("a pedal keeps its mechanism")
                    };
                    assert_eq!(detent, expected, "from {prior:?} at {steer}");
                }
            }
        }
    }

    /// Equal gear numbers of the two ladders are different gears: the driving display relies on a
    /// reverse turn reading its own ladder's row.
    #[test]
    fn a_turn_reads_the_engaged_ladders_radius() {
        let (_, tp) = compact_drivetrain();
        for (reverse, (tight, wide)) in [(false, (3.0, 8.0)), (true, (6.0, 16.0))] {
            for (detent, metres) in [(Detent::Tight, tight), (Detent::Wide, wide)] {
                let st = TransmissionState {
                    reverse,
                    steer: SteerState::Geared {
                        detent: Some(detent),
                        neutral_hold: false,
                    },
                    ..fresh(&tp)
                };
                assert_eq!(tp.turn(&st), Turn::Radius { detent, metres });
            }
        }
    }

    /// A gearbox brake without a sourced rating carries what both side brakes do, and only a
    /// gearbox that has one latches it: a turn on the spot relies on the mean staying held there.
    #[test]
    fn a_neutral_hold_is_worth_both_side_brakes_where_the_gearbox_has_one() {
        for (drivetrain, fitted) in [(tiger_drivetrain(), true), (lab_drivetrain(), false)] {
            let tp = drivetrain
                .admit()
                .expect("a fixture drivetrain is admitted");
            let mut state = tp.steering.untouched();
            tp.steering.latch_mean(&mut state);
            assert_eq!(
                tp.steer_order(1.0, &state).mean_stop_n(),
                fitted.then_some(2.0 * tp.brake_capacity_n)
            );
        }
    }

    /// A steering gear that cannot be built, or a table that contradicts its one crank ratio a
    /// detent, is refused before play by the field that must change. Designers rely on that name
    /// instead of a gear that quietly turns at another radius.
    #[test]
    fn an_inconsistent_steering_gear_is_refused_by_field() {
        // Fixture: a second gear of half the first's reduction, so of twice its radii.
        let on = Fitting {
            mount: DriveMount {
                sprocket_radius_m: 0.3,
                half_tread_m: 1.0,
                belt_inertia: 3_000.0,
                mass_kg: 18_000.0,
            },
            gears_fwd: &[40.0, 20.0],
            gears_rev: &[40.0],
            brake_capacity_n: 50_000.0,
            brake_static_factor: 1.2,
        };
        let (first, second) = ((3.0, 9.0), (6.0, 18.0));
        let stand_in = |note: &str| Some(Provenance::StandIn(note.into()));
        type Rows<'a> = [&'a [(f32, f32)]; 2];
        let whole: Rows = [&[first, second], &[first]];
        Geared::admit(whole, 1.0, 0.01, stand_in("no rating").as_ref(), &on)
            .expect("the fixture's own table is consistent");
        let broken: [(&str, Rows, f32, f32, Option<Provenance>); 12] = [
            ("radii", [&[first], &[first]], 1.0, 0.01, None),
            ("radii", [&[(-3.0, 9.0), second], &[first]], 1.0, 0.01, None),
            ("radii", [&[(9.0, 3.0), second], &[first]], 1.0, 0.01, None),
            ("radii", [&[first, (9.0, 18.0)], &[first]], 1.0, 0.01, None),
            ("radii", [&[first, (6.0, 27.0)], &[first]], 1.0, 0.01, None),
            ("reverse_radii", [&[first, second], &[]], 1.0, 0.01, None),
            (
                "reverse_radii",
                [&[first, second], &[second]],
                1.0,
                0.01,
                None,
            ),
            ("capacity", whole, 0.0, 0.01, None),
            ("capacity", whole, f32::NAN, 0.01, None),
            ("radius_rounding_share", whole, 1.0, 1.0, None),
            ("neutral_hold", whole, 1.0, 0.01, stand_in(" ")),
            (
                "neutral_hold",
                whole,
                1.0,
                0.01,
                Some(Provenance::Measured("a rating beside no number".into())),
            ),
        ];
        for (field, radii, capacity, rounding, hold) in broken {
            let error = Geared::admit(radii, capacity, rounding, hold.as_ref(), &on)
                .expect_err("the steering gear cannot be built")
                .to_string();
            assert!(
                error.contains(&format!("steering.Geared.{field}: ")) && error.contains("author"),
                "{field}: {error}"
            );
        }
    }
}
