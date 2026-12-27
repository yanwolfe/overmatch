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
//!
//! A road wheel hangs on a swing arm. Its state is one number, its axle's height over rest, and
//! [`SwingArm::moved`] alone says where the arm carries the axle at that height. A height is a
//! [`Lift`], which only an admitted [`Travel`] gives out, so no reader can ask an arm for a place it
//! does not reach.

use std::sync::Arc;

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

/// A road wheel on its swing arm, in the side plane `(z, y)`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SprungWheel {
    pub(crate) axle: Vec2,
    /// The pin-line radius the belt wraps it at (m).
    pub(crate) radius: f32,
    /// What the arm turns about.
    pub(crate) pivot: Vec2,
}

/// How far a side's road wheels travel down and up from rest (m), both ends within every arm's reach
/// and the wheels in order throughout. [`WrapCircles::travel`] alone admits one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Travel {
    droop: f32,
    rise: f32,
}

impl Travel {
    /// A test's own travel, for a wheel with no gear about it.
    #[cfg(test)]
    pub(crate) fn fixture(droop: f32, rise: f32) -> Self {
        Self { droop, rise }
    }

    pub(crate) fn droop(self) -> f32 {
        self.droop
    }

    pub(crate) fn rise(self) -> f32 {
        self.rise
    }

    /// The height `dy` over rest (m). A wheel stops at both ends: where its springs or its belt let
    /// it down no farther, and at the bump stop.
    pub(crate) fn at(self, dy: f32) -> Lift {
        Lift(dy.clamp(-self.droop, self.rise))
    }

    /// This travel under a belt that goes taut `droop` below rest (m).
    pub(crate) fn belted(self, droop: f32) -> Self {
        Self {
            droop: self.droop.min(droop),
            ..self
        }
    }
}

/// A road wheel's height over rest (m), within the [`Travel`] that gave it out.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lift(f32);

impl Lift {
    /// In every travel.
    pub(crate) const REST: Self = Self(0.0);

    pub(crate) fn height(self) -> f32 {
        self.0
    }
}

/// The refused travel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum TravelFault {
    /// This station's arm carries its axle less than `down` below rest and `up` above it (m).
    Reach { station: usize, down: f32, up: f32 },
    /// These neighbours come level fore and aft, and the belt loses their order.
    Crossing { front: WrapRole, rear: WrapRole },
}

/// A road wheel's swing arm in the side plane `(z, y)`: from what it turns about to its axle at rest.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SwingArm(Vec2);

impl SwingArm {
    /// A test's own arm, with no gear about it.
    #[cfg(test)]
    pub(crate) fn fixture(arm: Vec2) -> Self {
        Self(arm)
    }

    /// The square of its fore-aft length (m²) with the axle `dy` over rest: positive while the arm
    /// reaches that height.
    fn fore_aft_squared(self, dy: f32) -> f32 {
        self.0.x * self.0.x - dy * (2.0 * self.0.y + dy)
    }

    /// How far `(z, y)` it has carried its axle from rest at `lift`: the one law of where a road
    /// wheel stands, exactly zero at rest. The axle keeps its distance from the pivot, on the side
    /// it hangs.
    pub(crate) fn moved(self, lift: Lift) -> Vec2 {
        let squared = self.fore_aft_squared(lift.0);
        assert!(
            squared > 0.0,
            "a lift comes from the travel admitted for these very arms"
        );
        let aft = self.0.x;
        Vec2::new(aft.signum() * (squared.sqrt() - aft.abs()), lift.0)
    }

    /// How far it has turned about the hull's lateral axis at `lift` (rad), exactly zero at rest. A
    /// positive turn about the hull's `+x` takes `+y` to `+z`, so it lowers an angle in `(z, y)`.
    pub(crate) fn turned(self, lift: Lift) -> f32 {
        let now = self.0 + self.moved(lift);
        now.perp_dot(self.0).atan2(now.dot(self.0))
    }

    /// How far forward and how far aft of its rest place the axle comes over `travel`, as `z` (m).
    pub(crate) fn swept(self, travel: Travel) -> (f32, f32) {
        // An arm reaches farthest from its pivot where it stands level.
        [-travel.droop, -self.0.y, travel.rise]
            .map(|dy| self.moved(travel.at(dy)).x)
            .into_iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), z| {
                (low.min(z), high.max(z))
            })
    }

    /// The farthest it carries its axle from rest over `travel` (m): at one of its ends, since a
    /// chord grows with its angle.
    pub(crate) fn farthest(self, travel: Travel) -> f32 {
        [-travel.droop, travel.rise]
            .map(|dy| self.moved(travel.at(dy)).length())
            .into_iter()
            .fold(0.0, f32::max)
    }

    /// The heights over rest (m) at which the whole circle about the pivot stands `aft` of the
    /// rest axle, if it comes there.
    pub(crate) fn heights_at(self, aft: f32) -> Option<[f32; 2]> {
        let squared = self.0.y * self.0.y - aft * (2.0 * self.0.x + aft);
        (squared >= 0.0).then(|| [-1.0, 1.0].map(|end| end * squared.sqrt() - self.0.y))
    }

    /// The heights over rest (m) at which the whole circle about the pivot passes `radius` from
    /// `point`, `(z, y)` from the rest axle, if it does.
    pub(crate) fn heights_from(self, point: Vec2, radius: f32) -> Option<[f32; 2]> {
        // The two circles' equations differ by a line, square to the one from pivot to point, which
        // meets the axle's circle at both heights.
        let line = self.0 + point;
        let along = (point.length_squared() - radius * radius) / 2.0;
        let across = self.0.perp_dot(point);
        let squared = across * across - along * (along + 2.0 * self.0.dot(line));
        (squared >= 0.0).then(|| {
            [-1.0, 1.0].map(|end| {
                (along * line.y + (across + end * squared.sqrt()) * line.x) / line.length_squared()
            })
        })
    }
}

/// One side's wheels, each a centre `(z, y)` and the pin-line radius the belt wraps it at (m).
#[derive(Clone, PartialEq, Debug)]
pub struct WrapCircles {
    /// Front to rear: an end wheel, the road wheels, the other end wheel.
    circles: Vec<(Vec2, f32)>,
    /// What each road wheel's arm turns about, by station: hull-fixed, so every pose shares it.
    pivots: Arc<[Vec2]>,
    /// The end wheel at the front; the other one is at the rear.
    front: EndWheel,
}

impl WrapCircles {
    /// Order one side's wheels front to rear. What each road wheel brings along (`T`) comes back in
    /// the same order, so nothing else sorts. Centres and pivots are finite.
    pub(crate) fn front_to_rear<T>(
        sprocket: (Vec2, f32),
        idler: (Vec2, f32),
        mut road_wheels: Vec<(SprungWheel, T)>,
    ) -> Result<(Self, Vec<T>), NotAnEnd> {
        road_wheels.sort_by(|(a, _), (b, _)| a.axle.x.total_cmp(&b.axle.x));
        let (wheels, brought): (Vec<_>, Vec<_>) = road_wheels.into_iter().unzip();
        let (front, [first, last]) = if sprocket.0.x < idler.0.x {
            (EndWheel::Sprocket, [sprocket, idler])
        } else {
            (EndWheel::Idler, [idler, sprocket])
        };
        let mut circles = vec![first];
        circles.extend(wheels.iter().map(|wheel| (wheel.axle, wheel.radius)));
        circles.push(last);
        let side = Self {
            circles,
            pivots: wheels.iter().map(|wheel| wheel.pivot).collect(),
            front,
        };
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

    /// A test's own inline gear, whose road wheels bring nothing along. FIXTURE: each hangs level
    /// behind its pivot on an arm of 1 m.
    #[cfg(test)]
    pub(crate) fn fixture(
        sprocket: (Vec2, f32),
        road_wheels: &[(Vec2, f32)],
        idler: (Vec2, f32),
    ) -> Self {
        let hung = |&(axle, radius): &(Vec2, f32)| {
            let pivot = axle - Vec2::X;
            let wheel = SprungWheel {
                axle,
                radius,
                pivot,
            };
            (wheel, ())
        };
        Self::front_to_rear(sprocket, idler, road_wheels.iter().map(hung).collect())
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

    /// The arm the wheel of `station` hangs on, read from a gear at rest.
    pub(crate) fn arm(&self, station: usize) -> SwingArm {
        SwingArm(self.road_wheels()[station].0 - self.pivots[station])
    }

    /// Admit the road wheels' travel from `droop` below rest to `rise` above it (m), or name the arm
    /// that ends inside it or the neighbours that swing past each other.
    pub(crate) fn travel(&self, droop: f32, rise: f32) -> Result<Travel, TravelFault> {
        assert!(
            droop >= 0.0 && rise >= 0.0,
            "a static deflection and a bump stop, which the sheet's check admits positive alone"
        );
        for station in 0..self.road_wheels().len() {
            let arm = self.arm(station);
            // Concave in the height, so whatever holds at both ends holds between them.
            if ![-droop, rise]
                .into_iter()
                .all(|dy| arm.fore_aft_squared(dy) > 0.0)
            {
                return Err(TravelFault::Reach {
                    station,
                    down: arm.0.length() + arm.0.y,
                    up: arm.0.length() - arm.0.y,
                });
            }
        }
        let travel = Travel { droop, rise };
        let mut ahead: Option<(WrapRole, f32)> = None;
        for (role, (centre, _)) in self.roles() {
            let (foremost, rearmost) = match role {
                WrapRole::End(_) => (centre.x, centre.x),
                WrapRole::RoadWheel(station) => {
                    let (forward, aft) = self.arm(station).swept(travel);
                    (centre.x + forward, centre.x + aft)
                }
            };
            if let Some((front, reached)) = ahead
                && reached >= foremost
            {
                return Err(TravelFault::Crossing { front, rear: role });
            }
            ahead = Some((role, rearmost));
        }
        Ok(travel)
    }

    /// The gear with each road wheel at its station's `lift`. The end wheels are hull-fixed, and an
    /// admitted travel keeps the order.
    pub(crate) fn lifted(&self, lift: impl Fn(usize) -> Lift) -> Self {
        let mut posed = self.clone();
        let rear = posed.circles.len() - 1;
        for (station, (centre, _)) in posed.circles[1..rear].iter_mut().enumerate() {
            *centre += self.arm(station).moved(lift(station));
        }
        posed
    }

    /// [`Self::lifted`] to the heights over rest (m) a test states, on the least travel holding them.
    #[cfg(test)]
    pub(crate) fn raised(&self, height: impl Fn(usize) -> f32) -> Self {
        let heights: Vec<f32> = (0..self.road_wheels().len()).map(height).collect();
        let droop = heights.iter().fold(0.0_f32, |droop, dy| droop.max(-dy));
        let rise = heights.iter().fold(0.0_f32, |rise, &dy| rise.max(dy));
        let travel = self
            .travel(droop, rise)
            .expect("the fixture's arms reach the heights it asks for");
        self.lifted(|station| travel.at(heights[station]))
    }

    /// The first end wheel nested with another wheel of its side somewhere in the road wheels'
    /// `travel`. No line is tangent to two nested circles, so no belt goes round both. The nearest
    /// approach decides, and it can lie inside the travel. Two road wheels may nest: the belt goes
    /// round the outer of the pair.
    pub(crate) fn nested_end(&self, travel: Travel) -> Option<Nested> {
        self.roles()
            .filter(|(role, _)| matches!(role, WrapRole::End(_)))
            .flat_map(|end| self.roles().map(move |other| (end, other)))
            .filter(|((end, _), (other, _))| end != other)
            .find_map(|((end, (axle, end_radius)), (other, (centre, radius)))| {
                let apart = match other {
                    WrapRole::End(_) => axle.distance(centre),
                    WrapRole::RoadWheel(station) => {
                        // Nearest where the arm points at the end wheel's axle, or at an end.
                        let arm = self.arm(station);
                        let towards = (axle - self.pivots[station]).normalize_or_zero();
                        let facing = towards.y * arm.0.length() - arm.0.y;
                        [-travel.droop, facing, travel.rise]
                            .map(|dy| axle.distance(centre + arm.moved(travel.at(dy))))
                            .into_iter()
                            .fold(f32::INFINITY, f32::min)
                    }
                };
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
    use bevy::math::{Quat, Vec3};

    use super::*;

    /// FIXTURE: a wheel of 0.3 m on the axle line at `z`.
    fn at(z: f32) -> (Vec2, f32) {
        (Vec2::new(z, 0.5), 0.3)
    }

    /// FIXTURE: the road wheel [`at`] `z`, 0.3 m under a pivot 0.4 m ahead of it (`side` 1) or behind
    /// it (−1). Its arm is 0.5 m long, so it reaches 0.2 m down and 0.8 m up, and swings 0.1 m farther
    /// from the pivot as it comes level 0.3 m up.
    fn hung(z: f32, side: f32) -> SprungWheel {
        let (axle, radius) = at(z);
        SprungWheel {
            axle,
            radius,
            pivot: axle + Vec2::new(-0.4 * side, 0.3),
        }
    }

    /// FIXTURE: a gear of `wheels` between a sprocket at −2 m and an idler at `idler`.
    fn gear(wheels: &[SprungWheel], idler: f32) -> WrapCircles {
        let wheels = wheels.iter().map(|&wheel| (wheel, ())).collect();
        WrapCircles::front_to_rear(at(-2.0), at(idler), wheels)
            .expect("the fixture's end wheels stand at its ends")
            .0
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
            let declared = vec![
                (hung(1.0, 1.0), "c"),
                (hung(-1.0, 1.0), "a"),
                (hung(0.0, 1.0), "b"),
            ];
            let (side, brought) =
                WrapCircles::front_to_rear(at(sprocket), at(idler), declared).unwrap();
            assert_eq!(side.as_slice(), [-2.0, -1.0, 0.0, 1.0, 2.0].map(at));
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
            let wheels = vec![(hung(-1.0, 1.0), ()), (hung(1.0, 1.0), ())];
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

    /// The belt, the drawn wheel and the ground probe all stand a road wheel where its arm carries
    /// it: as high as asked, as far from its own pivot as at rest, on the side it hangs; and the
    /// drawn arm, turned about that pivot, ends at the axle. Mutants: an axle that rises straight,
    /// one that swings to the pivot's other side, a pivot left in the sheet's order, and an arm
    /// turned the other way. FIXTURE: a trailing and a leading arm, declared rear first.
    #[test]
    fn an_axle_swings_about_its_own_pivot_on_the_side_it_hangs() {
        let wheels = [hung(-1.0, 1.0), hung(1.0, -1.0)];
        let gear = gear(&[wheels[1], wheels[0]], 2.0);
        let travel = gear.travel(0.15, 0.7).expect("within both arms' reach");
        for dy in [-0.15, -0.05, 0.1, 0.3, 0.7] {
            let posed = gear.lifted(|_| travel.at(dy));
            let stations = wheels.iter().zip(posed.road_wheels()).enumerate();
            for (station, (wheel, &(centre, radius))) in stations {
                let (rest, swung) = (wheel.axle - wheel.pivot, centre - wheel.pivot);
                assert_eq!(radius, wheel.radius);
                assert!(
                    (centre.y - wheel.axle.y - dy).abs() < 1e-6,
                    "{dy}: {centre}"
                );
                assert!(
                    (swung.length() - rest.length()).abs() < 1e-6,
                    "{dy}: {centre}"
                );
                assert_eq!(swung.x.signum(), rest.x.signum(), "{dy}: {centre}");
                let turn = Quat::from_rotation_x(gear.arm(station).turned(travel.at(dy)));
                let end = turn * Vec3::new(0.0, rest.y, rest.x);
                assert!(
                    Vec2::new(end.z, end.y).distance(swung) < 1e-6,
                    "{dy}: the arm ends at {end}"
                );
            }
            assert_eq!(
                (posed.front(), posed.rear()),
                (gear.front(), gear.rear()),
                "the end wheels are hull-fixed"
            );
        }
        assert_eq!(gear.lifted(|_| Lift::REST), gear, "rest is exact");
        assert_eq!(gear.arm(0).turned(Lift::REST), 0.0, "rest is exact");
    }

    /// A height past an arm's reach has no place to stand the wheel, so no travel holds one: the
    /// refusal names the station and how far its arm goes. A mutant that checks the first arm alone or
    /// one end of the travel, or takes a wheel right under its pivot, fails. FIXTURE: the wheel in
    /// front hangs on an arm twice as long, which reaches every travel asked but the endless one.
    #[test]
    fn a_travel_past_an_arms_reach_is_refused() {
        for side in [1.0, -1.0] {
            let long = SprungWheel {
                pivot: at(-1.0).0 + Vec2::new(-0.8 * side, 0.6),
                ..hung(-1.0, side)
            };
            let gear = gear(&[long, hung(1.0, side)], 2.0);
            assert!(gear.travel(0.19, 0.79).is_ok());
            assert!(gear.travel(f32::INFINITY, 0.1).is_err());
            for (droop, rise) in [(0.21, 0.1), (0.1, 0.81)] {
                let Err(TravelFault::Reach { station, down, up }) = gear.travel(droop, rise) else {
                    panic!("{side}: {droop} m down and {rise} m up is past the arm");
                };
                assert_eq!(station, 1);
                assert!((down - 0.2).abs() < 1e-6 && (up - 0.8).abs() < 1e-6);
            }
        }
        let under = SprungWheel {
            pivot: at(0.0).0 + Vec2::Y * 0.3,
            ..hung(0.0, 1.0)
        };
        assert!(matches!(
            gear(&[under], 2.0).travel(0.0, 0.0),
            Err(TravelFault::Reach { station: 0, .. })
        ));
    }

    /// The belt wraps the wheels in their rest order, so no two neighbours may come level fore and
    /// aft anywhere in the travel, the end wheels included, and the refusal names the pair. FIXTURE:
    /// arms that swing their wheels towards each other, or one towards the idler. At the longest
    /// travel both ends of the arc stand clear and only its middle crosses.
    #[test]
    fn wheels_that_swing_past_each_other_are_refused() {
        let facing = gear(&[hung(-0.075, 1.0), hung(0.075, -1.0)], 2.0);
        assert!(facing.travel(0.1, 0.05).is_ok());
        for rise in [0.3, 0.6] {
            assert_eq!(
                facing.travel(0.1, rise),
                Err(TravelFault::Crossing {
                    front: WrapRole::RoadWheel(0),
                    rear: WrapRole::RoadWheel(1),
                }),
                "{rise}"
            );
        }
        let last = gear(&[hung(1.0, 1.0)], 1.05);
        assert!(last.travel(0.1, 0.05).is_ok());
        assert_eq!(
            last.travel(0.1, 0.6),
            Err(TravelFault::Crossing {
                front: WrapRole::RoadWheel(0),
                rear: WrapRole::End(EndWheel::Idler),
            })
        );
        let coaxial = gear(&[hung(0.0, 1.0), hung(0.0, -1.0)], 2.0);
        assert!(matches!(
            coaxial.travel(0.0, 0.0),
            Err(TravelFault::Crossing { .. })
        ));
    }

    /// The loop builders draw a tangent from an end wheel to whatever wheel comes next, and two
    /// nested circles have none: the belt would run through the wheel, or fold the loop inside
    /// out. FIXTURE: a 0.3 m sprocket and idler round two 0.5 m road wheels, one circle changed at
    /// a time. In one case the road wheel nests only while it passes the idler's height, which
    /// neither end of its travel shows. In the last a wheel droops past the idler: nearly straight
    /// down it nests, and on a short steep arm it swings clear.
    #[test]
    fn an_end_wheel_nested_with_another_wheel_is_found_in_any_pose() {
        use WrapRole::{End, RoadWheel};
        let (sprocket, idler) = ((Vec2::new(-2.0, 0.6), 0.3), (Vec2::new(2.0, 0.6), 0.3));
        let wheels = [-1.0, 1.0].map(|z| (Vec2::new(z, 0.5), 0.5));
        let nested = |sprocket, wheels: &[_], idler, droop, rise| {
            let gear = WrapCircles::fixture(sprocket, wheels, idler);
            let travel = (gear.travel(droop, rise)).expect("the fixture's arms reach its travel");
            gear.nested_end(travel)
        };
        assert_eq!(nested(sprocket, &wheels, idler, 0.2, 0.2), None);
        assert_eq!(
            nested(sprocket, &wheels, (Vec2::new(1.1, 0.55), 0.3), 0.0, 0.0),
            Some(Nested {
                outer: RoadWheel(1),
                inner: End(EndWheel::Idler),
            })
        );
        assert_eq!(
            nested((sprocket.0, 1.6), &wheels, idler, 0.0, 0.0),
            Some(Nested {
                outer: End(EndWheel::Sprocket),
                inner: RoadWheel(0),
            })
        );
        let inside = [wheels[0], (Vec2::new(0.9, 0.5), 0.2), wheels[1]];
        assert_eq!(nested(sprocket, &inside, idler, 0.0, 0.0), None);
        let high = (Vec2::new(1.1, 0.8), 0.3);
        assert_eq!(nested(sprocket, &wheels, high, 0.0, 0.0), None);
        let raised = wheels.map(|(axle, radius)| (axle + Vec2::Y * 0.6, radius));
        assert_eq!(nested(sprocket, &raised, high, 0.0, 0.0), None);
        assert_eq!(
            nested(sprocket, &wheels, high, 0.0, 0.6),
            Some(Nested {
                outer: RoadWheel(1),
                inner: End(EndWheel::Idler),
            })
        );
        let axle = Vec2::new(0.85, 0.65);
        let drooped = |pivot| {
            let wheel = SprungWheel {
                axle,
                radius: 0.48,
                pivot,
            };
            let gear = gear(&[wheel], 1.0);
            let travel = gear
                .travel(0.15, 0.0)
                .expect("the fixture's arm reaches it");
            gear.nested_end(travel)
        };
        assert_eq!(
            drooped(axle - Vec2::X),
            Some(Nested {
                outer: RoadWheel(0),
                inner: End(EndWheel::Idler),
            })
        );
        assert_eq!(drooped(axle + Vec2::new(-0.3, 0.15)), None);
    }
}
