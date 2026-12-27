//! The gunner's lay: where the gun must stand for the sight's mark to lie on a point.
//!
//! The sight hangs beside the bore, so a line of sight and the bore meet at one distance only.
//! This module owns that offset and the superelevation; nothing else adds either.
//!
//! Two frames, both with right +X, up +Y and forward −Z. The **gun frame** is the pitch servo's
//! node: its origin is the pivot and the bore runs along −Z. The **aim frame** is the yaw servo's
//! rest frame (`tank::servo_aim_frame`): its origin is on the axis the pivot turns about.

use bevy::prelude::*;

use crate::tank::ServoRole;

/// Where the gunner's two servos stand (radians): `yaw` about the aim frame's up, `pitch` about
/// the gun's right axis, positive raising the bore.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lay {
    pub yaw: f32,
    pub pitch: f32,
}

impl Lay {
    /// The lay whose bore runs along `bore` in the aim frame.
    pub fn along(bore: Vec3) -> Self {
        Self {
            yaw: ServoRole::Yaw.toward(bore),
            pitch: ServoRole::Pitch.toward(bore),
        }
    }

    /// The gun frame's orientation in the aim frame.
    pub fn rotation(self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch)
    }

    /// This lay after a turn of `turn` radians, yaw and pitch.
    pub fn turned(self, turn: Vec2) -> Self {
        Self {
            yaw: self.yaw + turn.x,
            pitch: self.pitch + turn.y,
        }
    }
}

/// `turn` (yaw and pitch, radians), or as much of it as a line of the glass, `above_axis` radians over
/// its axis, makes within `reach` radians of where that axis stands before the turn.
///
/// The two angles count as a flat pair, which is never less than the angle they make on the sphere,
/// so the bound holds everywhere. The line itself is within reach: the gate keeps the mark so
/// (`tank::GunnerView::shipped`).
pub fn within_reach(turn: Vec2, above_axis: f32, reach: f32) -> Vec2 {
    let line = Vec2::new(0.0, above_axis);
    if (line + turn).length() <= reach {
        return turn;
    }
    // The share of the turn at which `|line + share turn| = reach`.
    let along = line.dot(turn);
    let room = (reach * reach - line.length_squared()).max(0.0);
    let square = turn.length_squared();
    let share = ((along * along + square * room).sqrt() - along) / square;
    share * turn
}

/// How one tank's sight hangs on its gun and is lined up with its bore.
#[derive(Clone, Copy, Debug)]
pub struct SightLine {
    /// The gun's pivot in the aim frame at yaw zero.
    pivot: Vec3,
    /// The sight's lens in the gun frame.
    lens: Vec3,
    /// The zero line's direction in the gun frame: from the lens to the bore at the distance the
    /// sight is lined up at.
    zero: Dir3,
    /// How far below the zero line the glass's axis runs (radians).
    axis_below_zero: f32,
}

impl SightLine {
    /// `bore` is where the bore's line passes the pivot, right and up of it.
    pub fn new(
        pivot: Vec3,
        lens: Vec3,
        bore: Vec2,
        lined_up_at_m: f32,
        axis_below_zero: f32,
    ) -> Self {
        Self {
            pivot,
            lens,
            zero: Dir3::new(bore.extend(-lined_up_at_m) - lens).expect(
                "the sheet's gate keeps a lens finite and short of the distance its sight is \
                 lined up at",
            ),
            axis_below_zero,
        }
    }

    /// The lens in the gun frame.
    pub fn lens(&self) -> Vec3 {
        self.lens
    }

    /// The glass's axis in the gun frame.
    pub fn axis(&self) -> Dir3 {
        self.line(self.axis_below_zero)
    }

    /// The angle from the glass's axis up to the mark (radians).
    pub fn mark_above_axis(&self, superelevation: f32) -> f32 {
        self.axis_below_zero - superelevation
    }

    /// The mark's line in the gun frame, set down by `superelevation` from the zero line.
    pub fn line(&self, superelevation: f32) -> Dir3 {
        Quat::from_rotation_x(-superelevation) * self.zero
    }

    /// The mark's line of sight in the aim frame, with the gun at `lay` and the mark set down by
    /// `superelevation`.
    pub fn mark(&self, lay: Lay, superelevation: f32) -> Ray3d {
        let pose = self.gun_pose(lay);
        Ray3d::new(pose * self.lens, pose * self.line(superelevation))
    }

    /// The gun frame's pose in the aim frame.
    fn gun_pose(&self, lay: Lay) -> Isometry3d {
        Isometry3d::new(Quat::from_rotation_y(lay.yaw) * self.pivot, lay.rotation())
    }

    /// The lay that puts the mark, set down by `superelevation`, on `point` of the aim frame, and
    /// the point there the gun must look at for its servos to stand at that lay. The second is as
    /// far from the pivot as `point`, so a steep lay never takes it past the wire's bound.
    ///
    /// `None` where no lay does: the point is nearer than the mounting reaches round, or the bore
    /// would have to stand at the vertical or past it, where no point tells the two servos so.
    ///
    /// It never asks where the gun stands now, so a slewing turret cannot move the answer.
    pub fn lay_for(&self, point: Vec3, superelevation: f32) -> Option<(Lay, Vec3)> {
        // Resolution: the mark's distance `t` starts at the point's own and settles to under
        // 1e-8 rad of lay in two rounds from 3 m out (MEASURED over the fixtures below).
        const ROUNDS: usize = 2;

        let line = *self.line(superelevation);
        let ground_squared = point.x * point.x + point.z * point.z;
        let rise = point.y - self.pivot.y;
        let along = self.lens.dot(line);
        let mut t = ground_squared.sqrt().hypot(rise);
        for _ in 0..ROUNDS {
            // The point seen from the pivot, in the frame the lay's yaw turns the gun into.
            let right = self.lens.x + t * line.x;
            let ahead_squared = ground_squared - (self.pivot.x + right).powi(2);
            if ahead_squared <= 0.0 {
                return None;
            }
            let ahead = -ahead_squared.sqrt() - self.pivot.z;
            if ahead >= 0.0 {
                return None;
            }
            let short = self.lens.length_squared() - Vec3::new(right, rise, ahead).length_squared();
            if short >= 0.0 {
                return None;
            }
            t = -along + (along * along - short).sqrt();
        }
        let mark = self.lens + t * line;
        let reach = mark.y.hypot(mark.z);
        if rise.abs() > reach {
            return None;
        }
        let pitch = (rise / reach).asin() - mark.y.atan2(-mark.z);
        let forward = self.pivot + Quat::from_rotation_x(pitch) * mark;
        // The turn about +Y from `forward` to `point`, over the ground.
        let yaw = (point.x * forward.z - point.z * forward.x)
            .atan2(point.x * forward.x + point.z * forward.z);
        let away = mark.length();
        let level = away * pitch.cos();
        if level <= self.pivot.x.abs() {
            return None;
        }
        let ahead = (level * level - self.pivot.x * self.pivot.x).sqrt() - self.pivot.z;
        if ahead <= 0.0 {
            return None;
        }
        let look_at = Vec3::new(0.0, self.pivot.y + away * pitch.sin(), -ahead);
        Some((Lay { yaw, pitch }, Quat::from_rotation_y(yaw) * look_at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firecontrol::RangeTable;
    use crate::tank::shortest_angle;

    /// Fixture (m): the distance each fixture sight is lined up at.
    const LINED_UP_AT: f32 = 1000.0;

    /// Fixture mountings: the pivot off the turret's axis, the bore off the pivot, and a lens on
    /// either side of the bore, above and below it, ahead of the pivot and behind.
    fn mountings() -> [(SightLine, Vec3, Vec2); 4] {
        [
            (Vec3::ZERO, Vec3::ZERO, Vec2::ZERO),
            (
                Vec3::new(0.05, 0.4, -1.0),
                Vec3::new(-0.4, 0.05, -0.2),
                Vec2::new(0.0, 0.02),
            ),
            (
                Vec3::new(0.6, 0.4, -1.2),
                Vec3::new(-0.4, 0.1, -0.4),
                Vec2::new(0.05, 0.03),
            ),
            (
                Vec3::new(-0.6, 0.4, -1.2),
                Vec3::new(0.4, -0.1, 0.3),
                Vec2::new(-0.05, -0.03),
            ),
        ]
        .map(|(pivot, lens, bore)| {
            (
                SightLine::new(pivot, lens, bore, LINED_UP_AT, 0.03),
                pivot,
                bore,
            )
        })
    }

    /// Slack (rad) on an angle worked out in `f32`: tens of roundings at half a turn.
    const ROUND_OFF: f32 = 1e-5;

    /// The gunner relies on both halves: with the gun at the lay for a point, the mark lies on
    /// that point; and the point the client sends brings the servos to that same lay.
    ///
    /// Mutants: the pivot's place left out of either half, the bore taken to pass the pivot, the
    /// superelevation raised instead of lowered, a sign of the lens.
    #[test]
    fn the_mark_lies_on_the_point_its_lay_is_for() {
        for (sight, pivot, _) in mountings() {
            for superelevation in [0.0, 0.01, 0.09] {
                for (bearing, climb) in [(0.0_f32, 0.0_f32), (0.4, 0.2), (-1.7, -0.08), (3.1, 0.3)]
                {
                    for distance in [3.0_f32, 30.0, 800.0, 5000.0] {
                        let case = format!(
                            "{sight:?} at {superelevation}, {distance} m, bearing {bearing}, \
                             climb {climb}"
                        );
                        let point = Vec3::new(
                            -bearing.sin() * distance,
                            pivot.y + climb * distance,
                            -bearing.cos() * distance,
                        );
                        let (lay, sent) = sight.lay_for(point, superelevation).expect(&case);

                        let ray = sight.mark(lay, superelevation);
                        let aside = (point - ray.origin).cross(*ray.direction).length();
                        assert!(
                            aside < ROUND_OFF * distance,
                            "{case}: the mark passes {aside} m aside of the point"
                        );

                        let yaw = ServoRole::Yaw.toward(sent);
                        let from_pivot = Quat::from_rotation_y(-yaw) * sent - pivot;
                        let pitch = ServoRole::Pitch.toward(from_pivot);
                        let off = shortest_angle(yaw - lay.yaw)
                            .abs()
                            .max((pitch - lay.pitch).abs());
                        assert!(
                            off < ROUND_OFF,
                            "{case}: the servos stand at {yaw}, {pitch} for {lay:?}"
                        );
                    }
                }
            }
        }
    }

    /// The mouse turns the lay it reads back off the last point it set, which lies on whatever the
    /// mark met, rubble beside the hull included. So a point on the mark's line, far enough ahead for
    /// the mounting to have a lay for it, gives back the lay it was met at. Mutant: one round fewer,
    /// which walks the wanted point off a near thing.
    #[test]
    fn a_point_the_mark_met_gives_back_its_lay() {
        for (sight, ..) in mountings() {
            for pitch in [-0.6, -0.1, 0.0, 0.6] {
                for ahead in [1.0, 900.0] {
                    let lay = Lay { yaw: 1.2, pitch };
                    let point = sight.mark(lay, 0.01).get_point(ahead);
                    let (back, _) = sight.lay_for(point, 0.01).expect("a lay a metre ahead");
                    let off = Vec2::new(back.yaw - lay.yaw, back.pitch - lay.pitch);
                    assert!(off.length() < ROUND_OFF, "{sight:?} at {ahead} m: {off}");
                }
            }
        }
    }

    /// The gun holds where no lay exists, so each such place must answer `None` rather than an
    /// angle made of a refused root: on the turret's axis, inside the mounting, and overhead. The
    /// last would raise the bore past the vertical, where the servos would look down behind it.
    #[test]
    fn a_point_the_mark_cannot_reach_has_no_lay() {
        for (sight, pivot, _) in &mountings()[1..] {
            for point in [
                Vec3::ZERO,
                Vec3::new(0.0, pivot.y, -0.5 * pivot.z.abs()),
                Vec3::new(0.0, 1000.0, -0.3),
                Vec3::new(0.0, 1000.0, -5.0),
            ] {
                assert_eq!(sight.lay_for(point, 0.01), None, "{sight:?} for {point}");
            }
        }
    }

    /// The player sets the range and puts the mark on the target. A round then strikes the mark
    /// at the distance the sight is lined up at; elsewhere it strikes beside it by the lens's
    /// offset from the bore, less the share of the way to that distance.
    #[test]
    fn a_round_at_the_set_range_strikes_the_mark_where_the_sight_is_lined_up() {
        /// Slack (rad): the superelevation turns the mark about the lens and the bore about the
        /// pivot, so a lens ahead of the pivot adds its distance ahead times the superelevation.
        /// DERIVED: at most 0.4 m x 1.3e-5 rad for each metre of range here, 5e-6 rad, and as much
        /// again for `f32`. A twentieth of the least offset a lens beside the bore shows at 2 km.
        const SLACK: f32 = 1e-5;
        // Fixture round and the range table's own step.
        let (speed, drag_k) = (773.0, crate::ballistics::fixture_drag_k(0.088, 10.2));
        const DT: f32 = 0.005;
        let ranges = [100.0_f32, 500.0, LINED_UP_AT, 2000.0, 3000.0];
        let table = RangeTable::for_weapon(speed, drag_k, ranges[4]);

        for (sight, pivot, bore) in mountings() {
            for range in ranges {
                // Fixture target: level with the bore, straight ahead of the turret's axis, and the
                // range set away from the gun's pivot.
                let point = Vec3::new(0.0, pivot.y + bore.y, pivot.z - range);
                let (lay, _) = sight
                    .lay_for(point, table.superelevation(range))
                    .expect("a target straight ahead has a lay");
                let gun = sight.gun_pose(lay);
                let mut at = gun * bore.extend(0.0);
                let mut velocity = gun.rotation * Vec3::NEG_Z * speed;
                let struck = loop {
                    velocity = crate::ballistics::freeflight_step(velocity, drag_k, DT);
                    let next = at + velocity * DT;
                    if next.z <= point.z {
                        break at.lerp(next, (at.z - point.z) / (at.z - next.z));
                    }
                    at = next;
                };
                let beside = (struck - point).xy();
                let want = (bore - sight.lens.xy()) * (1.0 - range / LINED_UP_AT);
                assert!(
                    (beside - want).length() < SLACK * range,
                    "{sight:?} at {range} m: the round strikes {beside} m beside the mark, \
                     against {want}"
                );
            }
        }
    }
}
