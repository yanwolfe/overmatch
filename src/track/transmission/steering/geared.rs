//! Steering gears (the L600 family): the main clutch drives the belts' mean, and the crank drives
//! their difference through one ratio a detent. A radius is the tie's ratio over the engaged
//! gear's, so it holds at any belt speed, and an open or idle gearbox leaves a turn on the spot.

use super::*;
use crate::provenance::Labelled;

/// The pedal travel that takes each detent, one feel for every steering gear.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Detents {
    pub(crate) wide_on: Labelled<f32>,
    pub(crate) tight_on: Labelled<f32>,
}

impl Detents {
    const PATH: &str = "assets/driving/steering_gear.ron";

    /// The shipped data before [`Self::validate`] has admitted it.
    fn shipped() -> Self {
        crate::provenance::from_shipped_str(
            Self::PATH,
            include_str!("../../../../assets/driving/steering_gear.ron"),
        )
        .unwrap_or_else(|error| panic!("{error}"))
    }

    fn validate(&self) {
        let (wide, tight) = (&self.wide_on, &self.tight_on);
        assert!(
            0.0 < wide.value && wide.value < tight.value && tight.value < 1.0,
            "{}: author ordered wide_on < tight_on within (0, 1)",
            Self::PATH
        );
        assert!(
            [wide, tight]
                .iter()
                .all(|on| matches!(on.label, Provenance::Taste(_))),
            "{}: wide_on and tight_on must be labelled Taste; say how the pedal feels",
            Self::PATH
        );
        assert!(
            dead() <= wide.value,
            "{}: author wide_on at or past assets/driving/actuation.ron's dead, so an engaged \
             detent always asks the engine for its turn",
            Self::PATH
        );
    }

    /// A travel that holds the wide detent, half way along its band.
    #[cfg(test)]
    pub(crate) fn wide_travel(&self) -> f32 {
        0.5 * (self.wide_on.value + self.tight_on.value)
    }
}

pub(crate) fn detents() -> &'static Detents {
    static DATA: std::sync::LazyLock<Detents> = std::sync::LazyLock::new(|| {
        let data = Detents::shipped();
        data.validate();
        data
    });
    &DATA
}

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
    let on = detents();
    if travel >= on.tight_on.value {
        Some(Detent::Tight)
    } else {
        (travel >= on.wide_on.value).then_some(Detent::Wide)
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
        let _ = detents();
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

    fn path(&self, ratio: f32) -> DrivePath {
        DrivePath::Tied {
            ratio,
            capacity_n: self.capacity_n,
            mean_stop_n: self.neutral_hold_n,
        }
    }

    pub(super) fn paths(&self) -> Vec<DrivePath> {
        [0.0, self.crank_ratio.0, self.crank_ratio.1]
            .map(|ratio| self.path(ratio))
            .to_vec()
    }

    /// The tie follows the steer's own sign in either travel direction: the steering shaft is
    /// independent of the gearbox.
    pub(super) fn order(&self, tp: &TransmissionParams, steer: f32) -> SteerOrder {
        let ratio = match detent(steer) {
            None => 0.0,
            Some(Detent::Wide) => self.crank_ratio.1,
            Some(Detent::Tight) => self.crank_ratio.0,
        };
        let travel = steer.abs();
        SteerOrder {
            path: self.path(steer.signum() * ratio),
            power: if travel >= dead() {
                TurnPower::Crank(tp.launch_omega(travel.min(1.0)))
            } else {
                TurnPower::None
            },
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
    use crate::track::drive_fixture::{compact_drivetrain, fresh, lab_tp};

    /// Endpoint thresholds are outside the detents' domain and must be refused before play.
    #[test]
    #[should_panic(expected = "author ordered wide_on < tight_on within (0, 1)")]
    fn endpoint_threshold_is_refused_at_the_domain_gate() {
        let mut on = Detents::shipped();
        on.tight_on.value = 1.0; // Fixture: the always-reachable full-pedal endpoint.
        on.validate();
    }

    /// A detent inside the pedal's dead band would tie the belts to a crank nobody asks to turn:
    /// the drivetrain takes a crank speed from every tied turn.
    #[test]
    #[should_panic(expected = "author wide_on at or past")]
    fn a_detent_inside_the_dead_band_is_refused() {
        let mut on = Detents::shipped();
        on.wide_on.value = dead().next_down();
        on.validate();
    }

    /// One pedal travel selects one detent whatever was engaged: entry and release share a
    /// threshold. A retained exit band fails just below either one.
    #[test]
    fn a_detent_uses_one_threshold_from_every_history() {
        let (wide, tight) = (detents().wide_on.value, detents().tight_on.value);
        let tp = lab_tp();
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
                    let order = tp.steer_order(steer, false, TurnLimit::Unfelt);
                    state.follow(steer, &order, [0.0; 2]);
                    let SteerState::Geared { detent, .. } = state else {
                        panic!("a pedal keeps its mechanism")
                    };
                    assert_eq!(detent, expected, "from {prior:?} at {steer}");
                }
            }
        }
    }

    /// A gearbox brake without a sourced rating carries what both side brakes do, and only a
    /// gearbox that has one latches it: a turn on the spot relies on the mean staying held there.
    #[test]
    fn a_neutral_hold_is_worth_both_side_brakes_where_the_gearbox_has_one() {
        for (tp, fitted) in [(compact_drivetrain().1, true), (lab_tp(), false)] {
            let mut st = fresh(&tp);
            tp.steering.latch_mean(&mut st.steer);
            assert_eq!(st.steer.holds_mean(), fitted);
            assert_eq!(
                tp.steer_order(1.0, false, TurnLimit::Unfelt).mean_stop_n(),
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
        let broken: [(&str, Rows, f32, f32, Option<Provenance>); 13] = [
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
            ("capacity", whole, f32::INFINITY, 0.01, None),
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
