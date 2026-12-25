//! One side's running gear as the belt wraps it: pin-line circles in the hull-local side plane
//! `(z, y)`, front (`-z`) to rear, the hull-fixed sprocket and idler at the ends.
//!
//! The loop's builders read the front and the rear circle, the drive reads the sprocket and the
//! idler: the same two wheels, paired by where the sheet's sprocket node stands. A reader asks
//! [`WrapCircles`] for the one it means; none finds it by index.
//!
//! Every wheel stands inside the loop, so the belt turns them all the same way whichever end
//! drives. The drive end decides one thing: where the drawn loop starts
//! ([`WrapCircles::phase_origin`]).

use std::ops::RangeInclusive;

use bevy::math::Vec2;

use super::route::external_tangent;

/// A hull-fixed wheel that closes one end of the loop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EndWheel {
    Sprocket,
    Idler,
}

impl std::fmt::Display for EndWheel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Sprocket => "sprocket",
            Self::Idler => "idler",
        })
    }
}

/// The wheel a circle belongs to, for a report to name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum WrapRole {
    End(EndWheel),
    /// Road-wheel station, front to rear from 0.
    RoadWheel(usize),
}

impl std::fmt::Display for WrapRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::End(wheel) => write!(f, "{wheel}"),
            Self::RoadWheel(station) => write!(f, "road wheel {station}"),
        }
    }
}

/// The refused order: this sprocket or idler stands at neither end of its side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct NotAnEnd(pub(crate) EndWheel);

/// The refused pair: the `outer` wheel's circle holds the whole of the `inner` one's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Nested {
    pub(crate) outer: WrapRole,
    pub(crate) inner: WrapRole,
}

/// One side's wheels, each a centre `(z, y)` and the pin-line radius the belt wraps it at (m).
#[derive(Clone, PartialEq, Debug)]
pub struct WrapCircles {
    /// Front to rear: an end wheel, the road wheels, the other end wheel.
    circles: Vec<(Vec2, f32)>,
    /// The end wheel at the front; the other one is at the rear.
    front: EndWheel,
}

impl WrapCircles {
    /// Order one side's wheels front to rear, coincident road wheels in the order given. What each
    /// road wheel brings along (`T`) comes back in the same order, so nothing else sorts. Centres
    /// are finite.
    pub(crate) fn front_to_rear<T>(
        sprocket: (Vec2, f32),
        idler: (Vec2, f32),
        mut road_wheels: Vec<((Vec2, f32), T)>,
    ) -> Result<(Self, Vec<T>), NotAnEnd> {
        road_wheels.sort_by(|((a, _), _), ((b, _), _)| a.x.total_cmp(&b.x));
        let (wheels, brought): (Vec<_>, Vec<_>) = road_wheels.into_iter().unzip();
        let (front, [first, last]) = if sprocket.0.x < idler.0.x {
            (EndWheel::Sprocket, [sprocket, idler])
        } else {
            (EndWheel::Idler, [idler, sprocket])
        };
        let mut circles = vec![first];
        circles.extend(wheels);
        circles.push(last);
        let side = Self { circles, front };
        let z = |i: usize| side.circles[i].0.x;
        let rearmost = side.circles.len() - 1;
        if z(0) >= z(1) {
            return Err(NotAnEnd(side.front));
        }
        if z(rearmost - 1) >= z(rearmost) {
            return Err(NotAnEnd(side.rear_wheel()));
        }
        Ok((side, brought))
    }

    /// A test's own inline gear, whose road wheels bring nothing along.
    #[cfg(test)]
    pub(crate) fn fixture(
        sprocket: (Vec2, f32),
        road_wheels: &[(Vec2, f32)],
        idler: (Vec2, f32),
    ) -> Self {
        let wheels = road_wheels.iter().map(|&wheel| (wheel, ())).collect();
        Self::front_to_rear(sprocket, idler, wheels)
            .expect("the fixture's sprocket and idler are its end wheels")
            .0
    }

    fn rear_wheel(&self) -> EndWheel {
        match self.front {
            EndWheel::Sprocket => EndWheel::Idler,
            EndWheel::Idler => EndWheel::Sprocket,
        }
    }

    pub(crate) fn front(&self) -> (Vec2, f32) {
        self.circles[0]
    }

    pub(crate) fn rear(&self) -> (Vec2, f32) {
        self.circles[self.circles.len() - 1]
    }

    pub(crate) fn sprocket(&self) -> (Vec2, f32) {
        match self.front {
            EndWheel::Sprocket => self.front(),
            EndWheel::Idler => self.rear(),
        }
    }

    pub(crate) fn idler(&self) -> (Vec2, f32) {
        match self.front {
            EndWheel::Sprocket => self.rear(),
            EndWheel::Idler => self.front(),
        }
    }

    /// The sprung wheels, by station.
    pub(crate) fn road_wheels(&self) -> &[(Vec2, f32)] {
        &self.circles[1..self.circles.len() - 1]
    }

    /// Every circle front to rear, for a reader to whom all wheels are alike.
    pub(crate) fn iter(&self) -> std::slice::Iter<'_, (Vec2, f32)> {
        self.circles.iter()
    }

    /// Every circle front to rear, for the loop's own geometry.
    pub(super) fn as_slice(&self) -> &[(Vec2, f32)] {
        &self.circles
    }

    /// Every circle with the wheel it belongs to, front to rear.
    pub(crate) fn roles(&self) -> impl Iterator<Item = (WrapRole, (Vec2, f32))> {
        std::iter::once(WrapRole::End(self.front))
            .chain((0..self.road_wheels().len()).map(WrapRole::RoadWheel))
            .chain([WrapRole::End(self.rear_wheel())])
            .zip(self.circles.iter().copied())
    }

    /// The gear with each road wheel raised by its station's `lift` (m). The end wheels are
    /// hull-fixed, and vertical travel keeps the order.
    pub(crate) fn lifted(&self, lift: impl Fn(usize) -> f32) -> Self {
        let mut posed = self.clone();
        let rear = posed.circles.len() - 1;
        for (station, (centre, _)) in posed.circles[1..rear].iter_mut().enumerate() {
            centre.y += lift(station);
        }
        posed
    }

    /// The first end wheel nested with another wheel of its side while the road wheels travel over
    /// `lift` (m, up from here). No line is tangent to two nested circles, so no belt goes round
    /// both. The nearest approach decides, and it can lie inside the travel. Two road wheels may
    /// nest, as interleaved ones on one axle do: the belt goes round the outer of the pair.
    pub(crate) fn nested_end(&self, lift: RangeInclusive<f32>) -> Option<Nested> {
        self.roles()
            .filter(|(role, _)| matches!(role, WrapRole::End(_)))
            .flat_map(|end| self.roles().map(move |other| (end, other)))
            .filter(|((end, _), (other, _))| end != other)
            .find_map(|((end, (axle, end_radius)), (other, (centre, radius)))| {
                let travel = match other {
                    WrapRole::End(_) => 0.0,
                    WrapRole::RoadWheel(_) => (axle.y - centre.y).clamp(*lift.start(), *lift.end()),
                };
                let apart = axle.distance(centre + Vec2::Y * travel);
                (apart <= (end_radius - radius).abs()).then(|| {
                    let (outer, inner) = if end_radius > radius {
                        (end, other)
                    } else {
                        (other, end)
                    };
                    Nested { outer, inner }
                })
            })
    }

    /// The gear with every radius `by` metres larger: the shoe's outer face instead of its pins.
    pub(crate) fn grown(&self, by: f32) -> Self {
        let mut outer = self.clone();
        for (_, radius) in &mut outer.circles {
            *radius += by;
        }
        outer
    }

    /// The gear with a sprocket of another tooth count.
    #[cfg(any(feature = "dev_ui", test))]
    pub(crate) fn with_sprocket_radius(mut self, radius: f32) -> Self {
        let sprocket = match self.front {
            EndWheel::Sprocket => 0,
            EndWheel::Idler => self.circles.len() - 1,
        };
        self.circles[sprocket].1 = radius;
        self
    }

    /// The return run's ends in belt order, rear then front: the points where the end circles'
    /// upper common tangent leaves the rear one and lands on the front one.
    pub(crate) fn return_ends(&self) -> (Vec2, Vec2) {
        let ((rear, rear_radius), (front, front_radius)) = (self.rear(), self.front());
        external_tangent(rear, rear_radius, front, front_radius, 1.0)
    }

    /// Where belt phase zero seats a pin: the sprocket's end of the return run. Both circles of
    /// that tangent are hull-fixed, so suspension travel does not move it; the belt's other
    /// contact with the sprocket, where the ground run meets it, moves with the road wheels.
    pub(crate) fn phase_origin(&self) -> Vec2 {
        let (rear, front) = self.return_ends();
        match self.front {
            EndWheel::Sprocket => front,
            EndWheel::Idler => rear,
        }
    }

    /// The loop's two runs in belt order from [`Self::phase_origin`]. Under positive belt phase the
    /// ground run leaves a front sprocket and enters a rear one.
    pub(crate) fn runs_from_phase_origin<T>(&self, ground_run: T, return_run: T) -> [T; 2] {
        match self.front {
            EndWheel::Sprocket => [ground_run, return_run],
            EndWheel::Idler => [return_run, ground_run],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FIXTURE: a wheel of 0.3 m on the axle line at `z`.
    fn at(z: f32) -> (Vec2, f32) {
        (Vec2::new(z, 0.5), 0.3)
    }

    /// Every loop builder and the drive read a side through this order: front to rear by position
    /// whatever order the sheet declares, the sprocket and the idler found at either end, and what
    /// each road wheel brings kept with its own circle. A mutant that takes the sprocket for the
    /// front fails with the sprocket at the rear.
    #[test]
    fn a_side_is_ordered_by_position_with_its_sprocket_at_either_end() {
        for (sprocket, idler, [front, rear]) in [
            (-2.0, 2.0, [EndWheel::Sprocket, EndWheel::Idler]),
            (2.0, -2.0, [EndWheel::Idler, EndWheel::Sprocket]),
        ] {
            let declared = vec![(at(1.0), "b"), (at(-1.0), "a"), (at(1.0), "c")];
            let (side, brought) =
                WrapCircles::front_to_rear(at(sprocket), at(idler), declared).unwrap();
            assert_eq!(side.as_slice(), [-2.0, -1.0, 1.0, 1.0, 2.0].map(at));
            assert_eq!(brought, ["a", "b", "c"]);
            assert_eq!(
                (side.sprocket(), side.idler()),
                (at(sprocket), at(idler)),
                "sprocket at z = {sprocket}"
            );
            let roles: Vec<_> = side.roles().map(|(role, _)| role).collect();
            assert_eq!(
                roles,
                [
                    WrapRole::End(front),
                    WrapRole::RoadWheel(0),
                    WrapRole::RoadWheel(1),
                    WrapRole::RoadWheel(2),
                    WrapRole::End(rear),
                ]
            );
        }
    }

    /// The loop closes over its two end wheels, so a sprocket or an idler anywhere else has no
    /// order to give: the refusal names the wheel that is out of place. Fixture: road wheels at
    /// ±1 m, the misplaced wheel between them, level with one, or beside the other end wheel.
    #[test]
    fn an_end_wheel_that_is_not_at_an_end_is_refused() {
        let order = |sprocket: f32, idler: f32| {
            let wheels = vec![(at(-1.0), ()), (at(1.0), ())];
            WrapCircles::front_to_rear(at(sprocket), at(idler), wheels).map(|(side, _)| side)
        };
        for z in [0.0, -1.0, 1.0] {
            for end in [-2.0, 2.0] {
                assert_eq!(order(z, end), Err(NotAnEnd(EndWheel::Sprocket)), "{z}");
                assert_eq!(order(end, z), Err(NotAnEnd(EndWheel::Idler)), "{z}");
            }
        }
        assert_eq!(order(-3.0, -2.0), Err(NotAnEnd(EndWheel::Idler)));
        assert_eq!(order(2.0, 3.0), Err(NotAnEnd(EndWheel::Sprocket)));
    }

    /// The loop builders draw a tangent from an end wheel to whatever wheel comes next, and two
    /// nested circles have none: the belt would run through the wheel, or fold the loop inside
    /// out. FIXTURE: a 0.3 m sprocket and idler round two 0.5 m road wheels, one circle changed at
    /// a time. In the last case the road wheel nests only while it passes the idler's height,
    /// which neither end of its travel shows.
    #[test]
    fn an_end_wheel_nested_with_another_wheel_is_found_in_any_pose() {
        use WrapRole::{End, RoadWheel};
        let (sprocket, idler) = ((Vec2::new(-2.0, 0.6), 0.3), (Vec2::new(2.0, 0.6), 0.3));
        let wheels = [-1.0, 1.0].map(|z| (Vec2::new(z, 0.5), 0.5));
        let nested = |sprocket, wheels: &[_], idler, lift| {
            WrapCircles::fixture(sprocket, wheels, idler).nested_end(lift)
        };
        let still = 0.0..=0.0;
        assert_eq!(nested(sprocket, &wheels, idler, -0.2..=0.2), None);
        assert_eq!(
            nested(
                sprocket,
                &wheels,
                (Vec2::new(1.1, 0.55), 0.3),
                still.clone()
            ),
            Some(Nested {
                outer: RoadWheel(1),
                inner: End(EndWheel::Idler),
            })
        );
        assert_eq!(
            nested((sprocket.0, 1.6), &wheels, idler, still.clone()),
            Some(Nested {
                outer: End(EndWheel::Sprocket),
                inner: RoadWheel(0),
            })
        );
        let coaxial = [wheels[0], wheels[1], (wheels[1].0, 0.2)];
        assert_eq!(nested(sprocket, &coaxial, idler, still.clone()), None);
        let high = (Vec2::new(1.1, 0.8), 0.3);
        assert_eq!(nested(sprocket, &wheels, high, still), None);
        assert_eq!(nested(sprocket, &wheels, high, 0.6..=0.6), None);
        assert_eq!(
            nested(sprocket, &wheels, high, 0.0..=0.6),
            Some(Nested {
                outer: RoadWheel(1),
                inner: End(EndWheel::Idler),
            })
        );
    }
}
